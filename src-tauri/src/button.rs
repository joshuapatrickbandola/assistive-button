//! The floating button's behaviour: sizing, dragging, click detection,
//! snapping and auto-tuck.

use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{LogicalSize, Manager, Monitor, PhysicalPosition, State, WebviewWindow};

use crate::config;
use crate::geometry::{self, Edge, Rect};
use crate::shape;

const SNAP_DURATION: Duration = Duration::from_millis(180);
const FRAME: Duration = Duration::from_millis(15);
/// Windows reports one display change as a burst of messages while it settles.
const DISPLAY_SETTLE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonConfig {
    /// Diameter in logical pixels.
    pub size: f64,
    /// Gap from the screen edge after snapping, in logical pixels.
    pub edge_inset: f64,
    /// Pointer travel, in logical pixels, that turns a click into a drag.
    pub drag_threshold: f64,
    /// Slide half off the edge when idle.
    pub auto_tuck: bool,
}

impl Default for ButtonConfig {
    fn default() -> Self {
        Self {
            size: 48.0,
            edge_inset: 6.0,
            drag_threshold: 5.0,
            auto_tuck: false,
        }
    }
}

struct Drag {
    start: (f64, f64),
    /// Cursor offset inside the window in logical pixels, so it stays correct
    /// when the drag crosses onto a monitor with a different scale factor.
    grab: (f64, f64),
    moved: bool,
}

/// Where the button is docked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub monitor: Option<String>,
    pub edge: Edge,
    /// Position along the edge, 0 to 1.
    pub ratio: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            monitor: None,
            edge: Edge::Right,
            ratio: 0.5,
        }
    }
}

#[derive(Default)]
struct Inner {
    config: ButtonConfig,
    drag: Option<Drag>,
    placement: Placement,
    /// Bumped to cancel any animation still running.
    animation: u64,
    /// Bumped by every display change, so only the last of a burst acts.
    display_change: u64,
    tucked: bool,
    /// Screen area the window is clipped to, so a tucked half stays hidden
    /// rather than showing over the taskbar or a neighbouring monitor.
    clip: Option<Rect>,
}

#[derive(Default)]
pub struct Button(Mutex<Inner>);

impl Button {
    /// Restores a placement saved by an earlier run.
    pub fn restore(&self, placement: Placement) {
        self.lock().placement = placement;
    }

    // A poisoned lock only means an earlier call panicked; the state is still usable.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Reapplies the window's shape. Call after it resizes or moves while clipped.
pub fn refresh_shape(window: &WebviewWindow) -> tauri::Result<()> {
    let clip = window.state::<Button>().lock().clip;
    shape::apply(window, clip)
}

fn message(error: tauri::Error) -> String {
    error.to_string()
}

fn work_area(monitor: &Monitor) -> Rect {
    let area = monitor.work_area();
    Rect {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width as i32,
        height: area.size.height as i32,
    }
}

/// A logical measurement in the physical pixels of the given monitor.
fn physical(logical: f64, monitor: &Monitor) -> i32 {
    (logical * monitor.scale_factor()).round() as i32
}

/// Top-left corner of the button when docked as `placement` on `monitor`.
fn docked_position(config: ButtonConfig, placement: &Placement, monitor: &Monitor) -> (i32, i32) {
    let size = physical(config.size, monitor);
    geometry::docked(
        (size, size),
        work_area(monitor),
        placement.edge,
        placement.ratio,
        physical(config.edge_inset, monitor),
    )
}

/// The monitor under the window's centre, or the closest one.
fn monitor_for(window: &WebviewWindow, bounds: Rect) -> tauri::Result<Option<Monitor>> {
    let mut monitors = window.available_monitors()?;
    let areas: Vec<Rect> = monitors.iter().map(work_area).collect();
    Ok(geometry::closest_area(&areas, bounds.center()).map(|index| monitors.swap_remove(index)))
}

fn bounds(window: &WebviewWindow) -> tauri::Result<Rect> {
    let position = window.outer_position()?;
    let size = window.outer_size()?;
    Ok(Rect {
        x: position.x,
        y: position.y,
        width: size.width as i32,
        height: size.height as i32,
    })
}

/// Slides the window to `target`. A thread exists only while the slide runs.
fn animate_to(window: WebviewWindow, target: (i32, i32)) -> tauri::Result<()> {
    let from = window.outer_position()?;
    let generation = {
        let button = window.state::<Button>();
        let mut inner = button.lock();
        inner.animation += 1;
        inner.animation
    };
    thread::spawn(move || {
        let started = Instant::now();
        loop {
            let t = (started.elapsed().as_secs_f64() / SNAP_DURATION.as_secs_f64()).min(1.0);
            let eased = geometry::ease_out_cubic(t);
            let mix = |a: i32, b: i32| a + (f64::from(b - a) * eased).round() as i32;
            let position = PhysicalPosition::new(mix(from.x, target.0), mix(from.y, target.1));
            let frame = window.clone();
            // Checked on the main thread, where drags start, so a cancelled
            // frame can never land after a new drag has begun.
            let queued = window.run_on_main_thread(move || {
                if frame.state::<Button>().lock().animation == generation {
                    let _ = frame.set_position(position);
                    let _ = refresh_shape(&frame);
                }
            });
            let cancelled = window.state::<Button>().lock().animation != generation;
            if queued.is_err() || cancelled || t >= 1.0 {
                break;
            }
            thread::sleep(FRAME);
        }
    });
    Ok(())
}

/// Docks the button on the nearest edge of whichever monitor it is on.
fn snap(window: &WebviewWindow) -> tauri::Result<()> {
    let bounds = bounds(window)?;
    let Some(monitor) = monitor_for(window, bounds)? else {
        return Ok(());
    };
    let (target, placement) = {
        let button = window.state::<Button>();
        let mut inner = button.lock();
        let area = work_area(&monitor);
        let edge = geometry::nearest_edge(bounds, area);
        let inset = physical(inner.config.edge_inset, &monitor);
        inner.placement = Placement {
            monitor: monitor.name().cloned(),
            edge,
            ratio: geometry::ratio_along(bounds, area, edge, inset),
        };
        inner.tucked = false;
        let target = docked_position(inner.config, &inner.placement, &monitor);
        (target, inner.placement.clone())
    };
    // Losing the saved position is not worth failing the snap over.
    if let Err(error) = config::save_placement(window.app_handle(), &placement) {
        eprintln!("could not save the button position: {error}");
    }
    animate_to(window.clone(), target)
}

/// The saved monitor, or the primary one if it is not connected.
fn placement_monitor(
    window: &WebviewWindow,
    placement: &Placement,
) -> tauri::Result<Option<Monitor>> {
    let saved = window.available_monitors()?.into_iter().find(|monitor| {
        placement.monitor.is_some() && monitor.name() == placement.monitor.as_ref()
    });
    match saved {
        Some(monitor) => Ok(Some(monitor)),
        None => window.primary_monitor(),
    }
}

/// Moves the button straight to its saved placement. Falls back to the primary
/// monitor if the saved one is not connected, without forgetting it.
fn place(window: &WebviewWindow) -> tauri::Result<()> {
    let (config, placement) = {
        let button = window.state::<Button>();
        let mut inner = button.lock();
        inner.animation += 1;
        inner.tucked = false;
        inner.clip = None;
        (inner.config, inner.placement.clone())
    };
    let monitor = placement_monitor(window, &placement)?;
    window.set_size(LogicalSize::new(config.size, config.size))?;
    if let Some(monitor) = monitor {
        let (x, y) = docked_position(config, &placement, &monitor);
        window.set_position(PhysicalPosition::new(x, y))?;
        // Arriving on a monitor with another scale can resize the window.
        window.set_size(LogicalSize::new(config.size, config.size))?;
    }
    refresh_shape(window)
}

/// Moves the window so the cursor stays at the point where it grabbed it.
fn follow_cursor(window: &WebviewWindow, grab: (f64, f64)) -> tauri::Result<()> {
    let cursor = window.cursor_position()?;
    let scale = window.scale_factor()?;
    window.set_position(PhysicalPosition::new(
        (cursor.x - grab.0 * scale).round() as i32,
        (cursor.y - grab.1 * scale).round() as i32,
    ))
}

/// Re-docks after monitors, scaling or the taskbar change. A button whose
/// monitor was disconnected moves to the primary one.
pub fn on_display_changed(window: &WebviewWindow) {
    let change = {
        let button = window.state::<Button>();
        let mut inner = button.lock();
        inner.display_change += 1;
        inner.display_change
    };
    let window = window.clone();
    thread::spawn(move || {
        thread::sleep(DISPLAY_SETTLE);
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            let stale = {
                let button = target.state::<Button>();
                let inner = button.lock();
                inner.display_change != change || inner.drag.is_some()
            };
            if !stale && let Err(error) = place(&target) {
                eprintln!("could not re-dock the button: {error}");
            }
        });
    });
}

/// Applies the settings from the UI, then reveals the window.
#[tauri::command]
pub fn button_init(
    window: WebviewWindow,
    button: State<'_, Button>,
    config: ButtonConfig,
) -> Result<(), String> {
    button.lock().config = config;
    place(&window).map_err(message)?;
    window.show().map_err(message)
}

#[tauri::command]
pub fn drag_start(
    window: WebviewWindow,
    button: State<'_, Button>,
    grab_x: f64,
    grab_y: f64,
) -> Result<(), String> {
    // The press point comes from the pointer event: the cursor may already have
    // moved by the time this runs.
    let origin = window.outer_position().map_err(message)?;
    let scale = window.scale_factor().map_err(message)?;
    let mut inner = button.lock();
    inner.animation += 1;
    inner.tucked = false;
    inner.clip = None;
    inner.drag = Some(Drag {
        start: (
            f64::from(origin.x) + grab_x * scale,
            f64::from(origin.y) + grab_y * scale,
        ),
        grab: (grab_x, grab_y),
        moved: false,
    });
    drop(inner);
    refresh_shape(&window).map_err(message)
}

/// Follows the cursor. Returns true once the movement counts as a drag.
#[tauri::command]
pub fn drag_move(window: WebviewWindow, button: State<'_, Button>) -> Result<bool, String> {
    let cursor = window.cursor_position().map_err(message)?;
    let scale = window.scale_factor().map_err(message)?;
    // The lock is released before the window moves, which fires window events.
    let target = {
        let mut inner = button.lock();
        let threshold = inner.config.drag_threshold * scale;
        let Some(drag) = inner.drag.as_mut() else {
            return Ok(false);
        };
        if !drag.moved {
            let travel = (cursor.x - drag.start.0).hypot(cursor.y - drag.start.1);
            drag.moved = travel > threshold;
        }
        drag.moved.then_some(drag.grab)
    };
    if let Some(grab) = target {
        follow_cursor(&window, grab).map_err(message)?;
    }
    Ok(target.is_some())
}

/// Ends the gesture and snaps. Returns true if it was a click rather than a drag.
#[tauri::command]
pub fn drag_end(window: WebviewWindow, button: State<'_, Button>) -> Result<bool, String> {
    let Some(drag) = button.lock().drag.take() else {
        return Ok(false);
    };
    if drag.moved {
        // The final pointer events can arrive late or not at all, so catch up
        // with the cursor before choosing an edge.
        follow_cursor(&window, drag.grab).map_err(message)?;
    }
    // A click also snaps, in case the press interrupted an earlier snap.
    snap(&window).map_err(message)?;
    Ok(!drag.moved)
}

/// Slides the button half off its edge, or back. Does nothing if tucking is off,
/// a drag is in progress, or the cursor is still over the button.
#[tauri::command]
pub fn set_tucked(
    window: WebviewWindow,
    button: State<'_, Button>,
    tucked: bool,
) -> Result<(), String> {
    let (config, placement) = {
        let inner = button.lock();
        let unchanged = inner.tucked == tucked;
        if unchanged || inner.drag.is_some() || (tucked && !inner.config.auto_tuck) {
            return Ok(());
        }
        (inner.config, inner.placement.clone())
    };
    if tucked {
        let cursor = window.cursor_position().map_err(message)?;
        let area = bounds(&window).map_err(message)?;
        let (x, y) = (cursor.x as i32, cursor.y as i32);
        if (area.x..area.x + area.width).contains(&x) && (area.y..area.y + area.height).contains(&y)
        {
            return Ok(());
        }
    }
    let Some(monitor) = placement_monitor(&window, &placement).map_err(message)? else {
        return Ok(());
    };
    let target = if tucked {
        let size = physical(config.size, &monitor);
        geometry::tucked(
            (size, size),
            work_area(&monitor),
            placement.edge,
            placement.ratio,
            physical(config.edge_inset, &monitor),
        )
    } else {
        docked_position(config, &placement, &monitor)
    };
    {
        let mut inner = button.lock();
        inner.tucked = tucked;
        // Left in place while untucking; it has no effect once fully on screen.
        inner.clip = Some(work_area(&monitor));
    }
    animate_to(window, target).map_err(message)
}

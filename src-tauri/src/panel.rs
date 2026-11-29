//! Panels: small windows for things that do not fit in the ring, such as the
//! music controls. One is open at a time, created beside the button when asked
//! for and destroyed when closed.

use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WindowEvent};

use crate::edge::{Edge, Point, Rect};
use crate::report::log_error;
use crate::stage::Stage;
use crate::{media, note, popup, system};

/// Space between the button and the panel.
const GAP: f64 = 10.0;
/// Space kept to the sides of the work area.
const MARGIN: f64 = 8.0;
const LOAD_TIMEOUT: Duration = Duration::from_secs(6);
/// What the music panel watches the player as.
const WATCHER: &str = "panel";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Music,
    Launch,
    /// Volume and brightness sliders.
    Levels,
    /// The quick note.
    Note,
    /// Clipboard history.
    Clipboard,
}

impl Kind {
    /// The page, without its extension.
    fn page(self) -> &'static str {
        match self {
            Kind::Music => "music",
            Kind::Launch => "launch",
            Kind::Levels => "levels",
            Kind::Note => "note",
            Kind::Clipboard => "clipboard",
        }
    }

    /// Width and height in logical pixels. `rows` sizes panels that are lists.
    fn size(self, rows: u32) -> (f64, f64) {
        match self {
            Kind::Music => (312.0, 156.0),
            // A heading and one line for each row; longer lists scroll.
            Kind::Launch => (260.0, 44.0 + 36.0 * f64::from(rows.clamp(1, 9))),
            // A heading and one line for each slider.
            Kind::Levels => (300.0, 48.0 + 36.0 * f64::from(rows.clamp(1, 2))),
            Kind::Note => (300.0, 240.0),
            // Longer histories scroll.
            Kind::Clipboard => (300.0, 360.0),
        }
    }

    /// Starts or stops what the panel needs while it is open.
    fn set_active(self, app: &AppHandle, active: bool) {
        match self {
            // Both follow changes to the volume.
            Kind::Music | Kind::Levels => media::watch(app, WATCHER, active),
            // Whatever closed it, what was typed reaches the file.
            Kind::Note if !active => note::flush(app),
            Kind::Launch | Kind::Note | Kind::Clipboard => {}
        }
    }

    /// Whether clicking elsewhere closes it. The note floats instead, so it can
    /// be written while reading something else.
    fn closes_on_focus_loss(self) -> bool {
        self != Kind::Note
    }
}

#[derive(Default)]
struct Inner {
    /// Label and kind of the open panel. Events from older windows are ignored.
    current: Option<(String, Kind)>,
    previous_focus: isize,
}

#[derive(Default)]
pub struct Panel(Mutex<Inner>);

impl Panel {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// Where the panel goes: on the screen side of the button, centred on it, and
/// kept inside `area`. Everything is in physical pixels.
fn place(
    center: Point,
    edge: Edge,
    size: (i32, i32),
    area: Rect,
    scale: f64,
    button: f64,
) -> Point {
    let px = |logical: f64| (logical * scale).round() as i32;
    let (away, margin) = (px(button / 2.0 + GAP), px(MARGIN));
    let (x, y) = match edge {
        Edge::Left => (center.0 + away, center.1 - size.1 / 2),
        Edge::Right => (center.0 - away - size.0, center.1 - size.1 / 2),
        Edge::Top => (center.0 - size.0 / 2, center.1 + away),
        Edge::Bottom => (center.0 - size.0 / 2, center.1 - away - size.1),
    };
    let keep = |value: i32, start: i32, length: i32, own: i32| {
        value.clamp(
            start + margin,
            (start + length - own - margin).max(start + margin),
        )
    };
    (
        keep(x, area.x, area.width, size.0),
        keep(y, area.y, area.height, size.1),
    )
}

fn open_window(
    app: &AppHandle,
    kind: Kind,
    (width, height): (f64, f64),
) -> tauri::Result<tauri::WebviewWindow> {
    let button = app.state::<Stage>().button_center();
    let center = match button {
        Some(center) => center,
        None => {
            let cursor = app.cursor_position()?;
            (cursor.x as i32, cursor.y as i32)
        }
    };
    let rect = |x: i32, y: i32, width: u32, height: u32| Rect {
        x,
        y,
        width: width as i32,
        height: height as i32,
    };
    let monitor = app.available_monitors()?.into_iter().find(|m| {
        rect(
            m.position().x,
            m.position().y,
            m.size().width,
            m.size().height,
        )
        .contains(center)
    });
    let monitor = match monitor {
        Some(monitor) => Some(monitor),
        None => app.primary_monitor()?,
    };

    let window = popup::build_page(app, popup::PANEL, kind.page(), true)?;
    let logical = LogicalSize::new(width, height);
    window.set_size(logical)?;
    if let Some(monitor) = monitor {
        let bounds = rect(
            monitor.position().x,
            monitor.position().y,
            monitor.size().width,
            monitor.size().height,
        );
        let area = monitor.work_area();
        let work = rect(
            area.position.x,
            area.position.y,
            area.size.width,
            area.size.height,
        );
        let scale = monitor.scale_factor();
        // The button rests against its closest edge.
        let edge = Edge::ALL
            .into_iter()
            .min_by_key(|edge| edge.depth(bounds, center))
            .unwrap_or(Edge::Left);
        let size = (
            (width * scale).round() as i32,
            (height * scale).round() as i32,
        );
        let button = app.state::<Stage>().button_size();
        let (x, y) = place(center, edge, size, work, scale, button);
        window.set_position(PhysicalPosition::new(x, y))?;
        // Arriving on a monitor with another scale can change the size.
        window.set_size(logical)?;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(window)
}

/// Runs off the UI thread: creating windows from it would deadlock.
#[tauri::command]
pub async fn panel_open(app: AppHandle, kind: Kind, rows: Option<u32>) -> Result<(), String> {
    if app.state::<Panel>().lock().current.is_some() {
        return Ok(());
    }
    let previous_focus = system::foreground_window();
    // Started first, so the data is usually there by the time the page asks.
    kind.set_active(&app, true);
    let window = match open_window(&app, kind, kind.size(rows.unwrap_or(0))) {
        Ok(window) => window,
        Err(error) => {
            kind.set_active(&app, false);
            return Err(error.to_string());
        }
    };
    let label = window.label().to_owned();
    {
        let panel = app.state::<Panel>();
        let mut inner = panel.lock();
        inner.current = Some((label.clone(), kind));
        inner.previous_focus = previous_focus;
    }
    app.state::<Stage>().set_panel(true);

    let handle = app.clone();
    let own = label.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Destroyed => closed(&handle, &own),
        // Clicking elsewhere or switching apps closes it.
        WindowEvent::Focused(false)
            if kind.closes_on_focus_loss() && popup::focus_left_app(&handle) =>
        {
            close(&handle, false)
        }
        _ => {}
    });
    thread::spawn(move || {
        thread::sleep(LOAD_TIMEOUT);
        if !window.is_visible().unwrap_or(true) {
            log_error!("a panel did not load");
            let _ = window.destroy();
        }
    });
    Ok(())
}

/// The window with this label has gone, however that happened.
fn closed(app: &AppHandle, label: &str) {
    let kind = {
        let panel = app.state::<Panel>();
        let mut inner = panel.lock();
        match &inner.current {
            Some((current, kind)) if current == label => {
                let kind = *kind;
                inner.current = None;
                kind
            }
            _ => return,
        }
    };
    kind.set_active(app, false);
    app.state::<Stage>().set_panel(false);
}

/// Closes the panel, if it is open. `restore` gives the keyboard back to the app
/// that had it.
pub fn close(app: &AppHandle, restore: bool) {
    let (label, previous) = {
        let panel = app.state::<Panel>();
        let inner = panel.lock();
        let Some((label, _)) = inner.current.clone() else {
            return;
        };
        (label, inner.previous_focus)
    };
    if restore && !popup::focus_left_app(app) {
        system::activate_window(previous);
    }
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.destroy();
    }
    closed(app, &label);
}

/// Closes the panel, for Escape or its close button. `restore` is false when
/// something else is about to take the keyboard, such as an app just opened.
#[tauri::command]
pub fn panel_close(app: AppHandle, restore: Option<bool>) {
    close(&app, restore.unwrap_or(true));
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1032,
    };

    #[test]
    fn opens_on_the_screen_side_of_the_button() {
        let size = (312, 156);
        assert_eq!(
            place((24, 500), Edge::Left, size, AREA, 1.0, 48.0),
            (58, 422)
        );
        assert_eq!(
            place((1896, 500), Edge::Right, size, AREA, 1.0, 48.0),
            (1550, 422)
        );
        assert_eq!(
            place((900, 24), Edge::Top, size, AREA, 1.0, 48.0),
            (744, 58)
        );
        assert_eq!(
            place((900, 1008), Edge::Bottom, size, AREA, 1.0, 48.0),
            (744, 818)
        );
    }

    #[test]
    fn stands_clear_of_a_larger_button() {
        let size = (312, 156);
        assert_eq!(
            place((36, 500), Edge::Left, size, AREA, 1.0, 72.0),
            (82, 422)
        );
    }

    #[test]
    fn stays_inside_the_work_area_near_corners() {
        let size = (312, 156);
        assert_eq!(place((24, 64), Edge::Left, size, AREA, 1.0, 48.0), (58, 8));
        assert_eq!(
            place((24, 1010), Edge::Left, size, AREA, 1.0, 48.0),
            (58, 868)
        );
        assert_eq!(
            place((1855, 24), Edge::Top, size, AREA, 1.0, 48.0),
            (1600, 58)
        );
    }

    #[test]
    fn scales_its_spacing_and_works_left_of_the_primary_monitor() {
        let area = Rect {
            x: -2560,
            y: 0,
            width: 2560,
            height: 1400,
        };
        assert_eq!(
            place((-2524, 700), Edge::Left, (468, 234), area, 1.5, 48.0),
            (-2473, 583)
        );
    }
}

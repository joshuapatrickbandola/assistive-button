//! The floating button's behaviour: sizing, dragging and click detection.

use std::sync::{Mutex, MutexGuard};

use serde::Deserialize;
use tauri::{LogicalSize, PhysicalPosition, State, WebviewWindow};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonConfig {
    /// Diameter in logical pixels.
    pub size: f64,
    /// Pointer travel, in logical pixels, that turns a click into a drag.
    pub drag_threshold: f64,
}

impl Default for ButtonConfig {
    fn default() -> Self {
        Self {
            size: 48.0,
            drag_threshold: 5.0,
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

#[derive(Default)]
struct Inner {
    config: ButtonConfig,
    drag: Option<Drag>,
}

#[derive(Default)]
pub struct Button(Mutex<Inner>);

impl Button {
    // A poisoned lock only means an earlier call panicked; the state is still usable.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn message(error: tauri::Error) -> String {
    error.to_string()
}

/// Applies the settings from the UI, then reveals the window.
#[tauri::command]
pub fn button_init(
    window: WebviewWindow,
    button: State<'_, Button>,
    config: ButtonConfig,
) -> Result<(), String> {
    button.lock().config = config;
    window
        .set_size(LogicalSize::new(config.size, config.size))
        .map_err(message)?;
    window.show().map_err(message)
}

#[tauri::command]
pub fn drag_start(window: WebviewWindow, button: State<'_, Button>) -> Result<(), String> {
    let cursor = window.cursor_position().map_err(message)?;
    let origin = window.outer_position().map_err(message)?;
    let scale = window.scale_factor().map_err(message)?;
    button.lock().drag = Some(Drag {
        start: (cursor.x, cursor.y),
        grab: (
            (cursor.x - f64::from(origin.x)) / scale,
            (cursor.y - f64::from(origin.y)) / scale,
        ),
        moved: false,
    });
    Ok(())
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
        drag.moved.then(|| {
            PhysicalPosition::new(
                (cursor.x - drag.grab.0 * scale).round() as i32,
                (cursor.y - drag.grab.1 * scale).round() as i32,
            )
        })
    };
    if let Some(position) = target {
        window.set_position(position).map_err(message)?;
    }
    Ok(target.is_some())
}

/// Ends the gesture. Returns true if it was a click rather than a drag.
#[tauri::command]
pub fn drag_end(button: State<'_, Button>) -> bool {
    button.lock().drag.take().is_some_and(|drag| !drag.moved)
}

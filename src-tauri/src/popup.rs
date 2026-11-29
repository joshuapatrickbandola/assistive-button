//! Short-lived windows, such as the region selector and the toast. They are
//! created when needed and closed afterwards, so they cost next to nothing while
//! the app is idle.

use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::edge::Rect;
use crate::{preferences, system};

/// True once another app has the keyboard. Focus also moves between a window and
/// its web view, so losing it is not enough to tell.
pub fn focus_left_app(app: &AppHandle) -> bool {
    let foreground = system::foreground_window();
    foreground != 0
        && !app.webview_windows().iter().any(|(label, window)| {
            // The settings window is an ordinary window: going to it is leaving.
            label != preferences::LABEL
                && window
                    .hwnd()
                    .is_ok_and(|hwnd| hwnd.0 as isize == foreground)
        })
}

/// The calling popup has drawn itself. Toasts never take the keyboard.
#[tauri::command]
pub fn popup_ready(window: WebviewWindow) -> Result<(), String> {
    window.show().map_err(|error| error.to_string())?;
    if !window.label().starts_with(TOAST) {
        window.set_focus().map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub const SELECTOR: &str = "selector";
pub const TOAST: &str = "toast";
pub const PANEL: &str = "panel";

const TOAST_SIZE: (f64, f64) = (336.0, 96.0);
const TOAST_MARGIN: f64 = 16.0;

/// A label is only free again once its window is fully gone, so each is new.
fn label(kind: &str) -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("{kind}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

pub fn close_all(app: &AppHandle, kind: &str) {
    let prefix = format!("{kind}-");
    for (name, window) in app.webview_windows() {
        if name.starts_with(&prefix) {
            let _ = window.destroy();
        }
    }
}

fn build(app: &AppHandle, kind: &str, focusable: bool) -> tauri::Result<WebviewWindow> {
    build_page(app, kind, kind, focusable)
}

/// A popup of this `kind` showing `<page>.html`. It stays hidden until its page
/// asks to be shown, which avoids a blank flash.
pub fn build_page(
    app: &AppHandle,
    kind: &str,
    page: &str,
    focusable: bool,
) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
        app,
        label(kind),
        WebviewUrl::App(format!("{page}.html").into()),
    )
    .title(format!("Assistive Button {kind}"))
    .decorations(false)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .focused(false)
    .focusable(focusable)
    .visible(false)
    .build()
}

/// A borderless window covering exactly one monitor.
pub fn selector(app: &AppHandle, monitor: Rect) -> tauri::Result<WebviewWindow> {
    let window = build(app, SELECTOR, true)?;
    let position = PhysicalPosition::new(monitor.x, monitor.y);
    let size = PhysicalSize::new(monitor.width as u32, monitor.height as u32);
    window.set_shadow(false)?;
    window.set_position(position)?;
    window.set_size(size)?;
    // Arriving on a monitor with another scale can change the size.
    window.set_position(position)?;
    window.set_size(size)?;
    Ok(window)
}

/// A small window in the bottom-right corner of the monitor's work area.
pub fn toast(app: &AppHandle, monitor: Rect) -> tauri::Result<WebviewWindow> {
    close_all(app, TOAST);
    let window = build(app, TOAST, false)?;
    let found = app
        .available_monitors()?
        .into_iter()
        .find(|m| (m.position().x, m.position().y) == (monitor.x, monitor.y));
    // Moving there first gives the window that monitor's scale.
    window.set_position(PhysicalPosition::new(monitor.x, monitor.y))?;
    window.set_size(LogicalSize::new(TOAST_SIZE.0, TOAST_SIZE.1))?;
    if let Some(found) = found {
        let (area, scale) = (found.work_area(), found.scale_factor());
        let px = |logical: f64| (logical * scale).round() as i32;
        window.set_position(PhysicalPosition::new(
            area.position.x + area.size.width as i32 - px(TOAST_SIZE.0 + TOAST_MARGIN),
            area.position.y + area.size.height as i32 - px(TOAST_SIZE.1 + TOAST_MARGIN),
        ))?;
    }
    Ok(window)
}

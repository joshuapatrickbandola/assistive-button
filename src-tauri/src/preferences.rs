//! The settings window and the theme. The window is made when asked for and
//! destroyed when closed, so it costs nothing the rest of the time.

use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder};

use crate::report::log_error;

/// The window's label; it is also the name of its page.
pub const LABEL: &str = "settings";
const LOAD_TIMEOUT: Duration = Duration::from_secs(8);

/// Opens the settings window, or brings the open one to the front.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    // Creating a window from the UI thread, where the tray reports, deadlocks.
    thread::spawn(move || {
        if let Err(error) = open_now(&app) {
            log_error!("could not open the settings: {error}");
        }
    });
}

fn open_now(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("Assistive Button Settings")
        .inner_size(560.0, 720.0)
        .min_inner_size(440.0, 360.0)
        .center()
        // Shown by the page once drawn, which avoids a blank flash.
        .visible(false)
        .build()?;
    // A window that never loads must not linger unseen.
    thread::sleep(LOAD_TIMEOUT);
    if app.get_webview_window(LABEL).is_some() && !window.is_visible().unwrap_or(true) {
        log_error!("the settings window did not load");
        window.destroy()?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    System,
    Light,
    Dark,
}

/// Sets the theme of every window, including ones opened later.
#[tauri::command]
pub fn appearance_set(app: AppHandle, theme: Appearance) {
    app.set_theme(match theme {
        Appearance::System => None,
        Appearance::Light => Some(Theme::Light),
        Appearance::Dark => Some(Theme::Dark),
    });
}

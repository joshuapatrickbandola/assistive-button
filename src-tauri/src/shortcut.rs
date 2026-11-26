//! The global shortcut that opens the menu without the mouse.

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::stage::Stage;

/// Replaces the registered shortcut, for example `Ctrl+Alt+Space`. An empty
/// string means none. Fails if it cannot be parsed or another app owns it.
#[tauri::command]
pub fn set_shortcut(app: AppHandle, shortcut: String) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts
        .unregister_all()
        .map_err(|error| error.to_string())?;
    if shortcut.is_empty() {
        return Ok(());
    }
    shortcuts
        .on_shortcut(shortcut.as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<Stage>().summon();
            }
        })
        .map_err(|error| {
            let message = format!("could not register {shortcut}: {error}");
            eprintln!("{message}");
            message
        })
}

//! The global shortcut that opens the menu without the mouse.

use std::sync::{Mutex, MutexGuard};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::report::log_error;
use crate::stage::Stage;

/// The shortcut that is registered now; empty for none.
#[derive(Default)]
pub struct Current(Mutex<String>);

impl Current {
    fn lock(&self) -> MutexGuard<'_, String> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// Whether two spellings name the same keys.
fn same_keys(a: &str, b: &str) -> bool {
    matches!((a.parse::<Shortcut>(), b.parse::<Shortcut>()), (Ok(a), Ok(b)) if a == b)
}

/// What to tell the user about a shortcut that could not be registered.
fn explain(shortcut: &str) -> String {
    if shortcut.parse::<Shortcut>().is_err() {
        "The app does not understand these keys. Choose others in Settings.".into()
    } else {
        "Windows or another app may be using these keys. Choose others in Settings.".into()
    }
}

/// Replaces the registered shortcut, for example `Ctrl+Alt+Space`. An empty
/// string means none. If the new one cannot be parsed or another app owns it,
/// this fails and the old one stays.
#[tauri::command]
pub fn set_shortcut(app: AppHandle, shortcut: String) -> Result<(), String> {
    let state = app.state::<Current>();
    let mut current = state.lock();
    if *current == shortcut || same_keys(&current, &shortcut) {
        return Ok(());
    }
    let shortcuts = app.global_shortcut();
    if !shortcut.is_empty() {
        // Registered before the old one goes, so a failure changes nothing.
        shortcuts
            .on_shortcut(shortcut.as_str(), |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    app.state::<Stage>().summon();
                }
            })
            .map_err(|error| {
                log_error!("could not register {shortcut}: {error}");
                explain(&shortcut)
            })?;
    }
    if !current.is_empty() {
        shortcuts
            .unregister(current.as_str())
            .map_err(|error| error.to_string())?;
    }
    *current = shortcut;
    Ok(())
}

/// The shortcut in use, which differs from the setting if that one was taken.
#[tauri::command]
pub fn shortcut_current(app: AppHandle) -> String {
    app.state::<Current>().lock().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_shortcut_is_explained_in_plain_words() {
        assert!(explain("Ctrl+Alt+J").contains("another app"));
        assert!(explain("Ctrl+Nonsense").contains("does not understand"));
    }

    #[test]
    fn the_order_and_spelling_of_keys_do_not_matter() {
        assert!(same_keys("Ctrl+Alt+B", "Alt+Control+KeyB"));
        assert!(!same_keys("Ctrl+Alt+B", "Ctrl+Alt+N"));
        assert!(!same_keys("", ""));
        assert!(!same_keys("nonsense", "nonsense"));
    }
}

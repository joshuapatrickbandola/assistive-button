//! The music panel's window.

use tauri::AppHandle;

/// Closes the panel, if it is open. The window arrives in the next commit.
pub fn close(_app: &AppHandle, _restore: bool) {}

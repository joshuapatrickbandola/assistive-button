//! Opens the Launch list's folders, apps, files and links, as double-clicking
//! them would.

use std::path::PathBuf;
use std::thread;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::capture;

/// A folder every setup has, so it needs no path in the settings.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Folder {
    Downloads,
    Screenshots,
}

/// Opens one of the built-in folders. `capture_folder` is the screenshot folder
/// from the settings, empty for the default.
#[tauri::command]
pub async fn launch_folder(
    app: AppHandle,
    folder: Folder,
    capture_folder: String,
) -> Result<(), String> {
    let path: PathBuf = match folder {
        Folder::Downloads => app
            .path()
            .download_dir()
            .map_err(|error| error.to_string())?,
        Folder::Screenshots => {
            let path = capture::target_folder(&app, &capture_folder)?;
            // It may not exist until the first capture.
            std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
            path
        }
    };
    open(path.into_os_string())
}

/// Opens a favourite from the settings: a path to an app, file or folder, or a
/// link such as `https://example.com`.
#[tauri::command]
pub async fn launch_open(target: String) -> Result<(), String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("this shortcut has no target".into());
    }
    open(target.into())
}

#[cfg(windows)]
fn open(target: std::ffi::OsString) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let wide: Vec<u16> = target.encode_wide().chain([0]).collect();
    // Some shell handlers need a single-threaded apartment, so this gets a
    // thread of its own.
    let code = thread::spawn(move || {
        // SAFETY: `wide` is null-terminated and outlives the call, and COM is
        // balanced on this thread. No arguments are passed to the target.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let result = ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if initialised {
                CoUninitialize();
            }
            result.0 as isize
        }
    })
    .join()
    .map_err(|_| "could not open it".to_owned())?;
    outcome(code)
}

#[cfg(not(windows))]
fn open(_target: std::ffi::OsString) -> Result<(), String> {
    Err("only supported on Windows".into())
}

/// `ShellExecuteW` reports success as a number above 32.
fn outcome(code: isize) -> Result<(), String> {
    match code {
        33.. => Ok(()),
        2 | 3 => Err("it was not found. Check the path in the settings.".into()),
        5 => Err("Windows denied access to it.".into()),
        31 => Err("no app is set up to open it.".into()),
        other => Err(format!("Windows could not open it (code {other}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_why_something_did_not_open() {
        assert!(outcome(42).is_ok());
        assert!(outcome(2).unwrap_err().contains("not found"));
        assert!(outcome(31).unwrap_err().contains("no app"));
        assert!(outcome(8).unwrap_err().contains("code 8"));
    }
}

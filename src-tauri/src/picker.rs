//! The standard Windows dialog for choosing a folder or a file.

use std::thread;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::preferences;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wanted {
    Folder,
    File,
}

/// Asks the user to choose. `None` means they cancelled.
#[tauri::command]
pub async fn pick_path(app: AppHandle, wanted: Wanted) -> Result<Option<String>, String> {
    // The dialog belongs to the settings window, which waits behind it.
    let owner = app
        .get_webview_window(preferences::LABEL)
        .and_then(|window| window.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    // Shell dialogs need a single-threaded apartment, so this gets a thread of
    // its own, which the dialog may block for as long as it is open.
    thread::spawn(move || show(wanted, owner))
        .join()
        .map_err(|_| "the dialog failed".to_owned())?
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn show(wanted: Wanted, owner: isize) -> windows::core::Result<Option<String>> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
        SIGDN_FILESYSPATH,
    };

    let ask = || -> windows::core::Result<Option<String>> {
        // SAFETY: COM is initialised on this thread for as long as the dialog
        // lives, and the returned string is freed once copied.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
            if wanted == Wanted::Folder {
                options |= FOS_PICKFOLDERS;
            }
            dialog.SetOptions(options)?;
            let owner = (owner != 0).then_some(HWND(owner as *mut _));
            if let Err(error) = dialog.Show(owner) {
                return if error.code() == ERROR_CANCELLED.to_hresult() {
                    Ok(None)
                } else {
                    Err(error)
                };
            }
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = name.to_string();
            CoTaskMemFree(Some(name.0 as *const _));
            Ok(path.ok())
        }
    };
    // SAFETY: balanced below, after everything made through COM is gone.
    let initialised = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = ask();
    if initialised {
        // SAFETY: balances the successful call above.
        unsafe { CoUninitialize() };
    }
    result
}

#[cfg(not(windows))]
fn show(_wanted: Wanted, _owner: isize) -> Result<Option<String>, String> {
    Err("only supported on Windows".into())
}

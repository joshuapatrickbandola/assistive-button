//! Native window messages that Tauri does not expose.

use tauri::WebviewWindow;

/// Lets the window be narrower than the system's minimum for a top-level window
/// (about 136px), which would otherwise leave an invisible click-blocking strip.
#[cfg(windows)]
pub fn install(window: &WebviewWindow) -> tauri::Result<()> {
    use windows::Win32::UI::Shell::SetWindowSubclass;

    let hwnd = window.hwnd()?;
    // SAFETY: called on the thread that owns the window; `subclass` has the
    // required signature and uses no per-window data.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass), 1, 0);
    }
    Ok(())
}

#[cfg(windows)]
unsafe extern "system" fn subclass(
    hwnd: windows::Win32::Foundation::HWND,
    message: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{MINMAXINFO, WM_GETMINMAXINFO};

    // SAFETY: forwarding the unmodified message to the rest of the chain. For
    // WM_GETMINMAXINFO, `lparam` points to a MINMAXINFO owned by the system.
    unsafe {
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if message == WM_GETMINMAXINFO {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            info.ptMinTrackSize.x = 1;
            info.ptMinTrackSize.y = 1;
        }
        result
    }
}

#[cfg(not(windows))]
pub fn install(_window: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

//! Native window messages that Tauri does not expose.

use tauri::WebviewWindow;

#[cfg(windows)]
type Callback = Box<dyn Fn()>;

/// Calls `on_display_changed` when monitors, scaling or the work area change. It
/// runs inside the window procedure, so it must not move the window itself.
#[cfg(windows)]
pub fn install(
    window: &WebviewWindow,
    on_display_changed: impl Fn() + 'static,
) -> tauri::Result<()> {
    use windows::Win32::UI::Shell::SetWindowSubclass;

    let hwnd = window.hwnd()?;
    // Installed once and needed for as long as the app runs, so never freed.
    let callback: *mut Callback = Box::into_raw(Box::new(Box::new(on_display_changed)));
    // SAFETY: called on the thread that owns the window; `subclass` has the
    // required signature, and its data pointer stays valid for the app's life.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass), 1, callback as usize);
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
    data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE,
    };

    // SAFETY: forwards the unmodified message to the rest of the chain. `data` is
    // the callback pointer passed to `SetWindowSubclass`.
    unsafe {
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        let work_area_changed =
            message == WM_SETTINGCHANGE && wparam.0 == SPI_SETWORKAREA.0 as usize;
        if work_area_changed || matches!(message, WM_DISPLAYCHANGE | WM_DPICHANGED) {
            (*(data as *const Callback))();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn install(
    _window: &WebviewWindow,
    _on_display_changed: impl Fn() + 'static,
) -> tauri::Result<()> {
    Ok(())
}

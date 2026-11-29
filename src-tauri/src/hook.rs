//! Native window messages that Tauri does not expose.

use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// Monitors, scaling or the work area changed.
    Display,
    /// Something was copied. Sent only while the window listens for it.
    Clipboard,
    /// A fullscreen app may have opened or closed.
    Fullscreen,
}

#[cfg(windows)]
type Callback = Box<dyn Fn(Event)>;

/// Calls `on_event` for those messages. It runs inside the window procedure, so
/// it must return quickly and not move the window itself.
#[cfg(windows)]
pub fn install(window: &WebviewWindow, on_event: impl Fn(Event) + 'static) -> tauri::Result<()> {
    use windows::Win32::UI::Shell::SetWindowSubclass;

    let hwnd = window.hwnd()?;
    // Installed once and needed for as long as the app runs, so never freed.
    let callback: *mut Callback = Box::into_raw(Box::new(Box::new(on_event)));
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
    use windows::Win32::UI::Shell::{ABN_FULLSCREENAPP, DefSubclassProc};
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETWORKAREA, WM_CLIPBOARDUPDATE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE,
    };

    // SAFETY: forwards the unmodified message to the rest of the chain. `data` is
    // the callback pointer passed to `SetWindowSubclass`.
    unsafe {
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        let work_area_changed =
            message == WM_SETTINGCHANGE && wparam.0 == SPI_SETWORKAREA.0 as usize;
        let event = if work_area_changed || matches!(message, WM_DISPLAYCHANGE | WM_DPICHANGED) {
            Some(Event::Display)
        } else if message == WM_CLIPBOARDUPDATE {
            Some(Event::Clipboard)
        } else if message == crate::fullscreen::platform::NOTICE
            && wparam.0 == ABN_FULLSCREENAPP as usize
        {
            Some(Event::Fullscreen)
        } else {
            None
        };
        if let Some(event) = event {
            (*(data as *const Callback))(event);
        }
        result
    }
}

#[cfg(not(windows))]
pub fn install(_window: &WebviewWindow, _on_event: impl Fn(Event) + 'static) -> tauri::Result<()> {
    Ok(())
}

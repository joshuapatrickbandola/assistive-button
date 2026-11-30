//! Native window messages that Tauri does not expose.

use tauri::WebviewWindow;

use crate::report::log_error;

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
/// it must return quickly and not move the window itself. It also takes the
/// window's frame away for good; see [`crate::frame`].
#[cfg(windows)]
pub fn install(window: &WebviewWindow, on_event: impl Fn(Event) + 'static) -> tauri::Result<()> {
    use windows::Win32::UI::Shell::SetWindowSubclass;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos,
    };

    let hwnd = window.hwnd()?;
    // Installed once and needed for as long as the app runs, so never freed.
    let callback: *mut Callback = Box::into_raw(Box::new(Box::new(on_event)));
    // SAFETY: called on the thread that owns the window; `subclass` has the
    // required signature, and its data pointer stays valid for the app's life.
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass), 1, callback as usize);
        // Setting the styles again sends them through the subclass, which takes
        // the frame off the ones the window already has.
        for which in [GWL_STYLE, GWL_EXSTYLE] {
            SetWindowLongW(hwnd, which, GetWindowLongW(hwnd, which));
        }
        let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        if let Err(error) = SetWindowPos(hwnd, None, 0, 0, 0, 0, flags) {
            log_error!("could not redo the button's window frame: {error}");
        }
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
        GWL_EXSTYLE, GWL_STYLE, SPI_SETWORKAREA, STYLESTRUCT, WM_CLIPBOARDUPDATE, WM_DISPLAYCHANGE,
        WM_DPICHANGED, WM_NCACTIVATE, WM_NCPAINT, WM_SETTINGCHANGE, WM_STYLECHANGING,
    };

    // SAFETY: for `WM_STYLECHANGING`, `lparam` points to the styles about to be
    // set, which may be changed; nothing else is altered before the message goes
    // on down the chain. `data` is the callback pointer passed to
    // `SetWindowSubclass`.
    unsafe {
        // The library asks for a title bar again with every change it makes.
        if message == WM_STYLECHANGING {
            let styles = &mut *(lparam.0 as *mut STYLESTRUCT);
            if wparam.0 as i32 == GWL_STYLE.0 {
                styles.styleNew = crate::frame::style(styles.styleNew);
            } else if wparam.0 as i32 == GWL_EXSTYLE.0 {
                styles.styleNew = crate::frame::extended_style(styles.styleNew);
            }
        }
        // There is no frame to paint.
        if message == WM_NCPAINT {
            return windows::Win32::Foundation::LRESULT(0);
        }
        // Nor one to repaint as the window gains or loses the keyboard. The
        // message itself must still get through, so this is the documented way
        // of asking the default handling not to paint.
        let lparam = match message {
            WM_NCACTIVATE => windows::Win32::Foundation::LPARAM(-1),
            _ => lparam,
        };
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

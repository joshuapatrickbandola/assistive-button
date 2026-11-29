//! Small questions for the operating system.

use crate::edge::{Edge, Rect};
use crate::report::log_error;

/// Whether any mouse button is physically held right now.
#[cfg(windows)]
pub fn mouse_button_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        // SAFETY: no pointers; the top bit of the result means "down now".
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// Whether a fullscreen app, game or presentation is in front. `None` while one
/// of this app's own windows is, such as the region selector, which covers the
/// screen without being what the user is doing.
#[cfg(windows)]
pub fn fullscreen_app_active() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let mut owner = 0;
    // SAFETY: Windows checks the handle; the owner is written to a live local.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
    (owner != std::process::id()).then(front_is_fullscreen)
}

#[cfg(windows)]
fn front_is_fullscreen() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
        SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, WS_CAPTION,
    };

    // SAFETY: plain queries; every pointer passed is to a live local.
    unsafe {
        if let Ok(state) = SHQueryUserNotificationState()
            && [
                QUNS_BUSY,
                QUNS_RUNNING_D3D_FULL_SCREEN,
                QUNS_PRESENTATION_MODE,
            ]
            .contains(&state)
        {
            return true;
        }
        // Borderless fullscreen windows are not always reported above.
        let window = GetForegroundWindow();
        if window.is_invalid() {
            return false;
        }
        let mut class = [0u16; 32];
        let length = GetClassNameW(window, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        // The desktop covers the whole monitor without being an app.
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        // A maximised window can cover the monitor too, but keeps its caption.
        if GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut bounds = RECT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if GetWindowRect(window, &mut bounds).is_err()
            || !GetMonitorInfoW(monitor, &mut info).as_bool()
        {
            return false;
        }
        let screen = info.rcMonitor;
        bounds.left <= screen.left
            && bounds.top <= screen.top
            && bounds.right >= screen.right
            && bounds.bottom >= screen.bottom
    }
}

/// The window the user is working in, as an opaque handle.
#[cfg(windows)]
pub fn foreground_window() -> isize {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: a plain query with no arguments.
    unsafe { GetForegroundWindow().0 as isize }
}

/// Brings a window from [`foreground_window`] back to the front.
#[cfg(windows)]
pub fn activate_window(handle: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    // SAFETY: Windows validates the handle; a stale one just fails.
    unsafe {
        let _ = SetForegroundWindow(HWND(handle as *mut _));
    }
}

#[cfg(not(windows))]
pub fn foreground_window() -> isize {
    0
}

#[cfg(not(windows))]
pub fn activate_window(_handle: isize) {}

/// The Windows notification sound, as set in the sound settings.
#[cfg(windows)]
pub fn alert_sound() {
    use windows::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK;
    // SAFETY: takes a sound type only; it plays in the background.
    if let Err(error) = unsafe { MessageBeep(MB_ICONASTERISK) } {
        log_error!("could not play the alert sound: {error}");
    }
}

#[cfg(not(windows))]
pub fn alert_sound() {}

/// Edges of a monitor that hold a taskbar, whether it reserves space or hides.
pub fn taskbar_edges(bounds: Rect, work_area: Rect) -> Vec<Edge> {
    let reserved = |edge| match edge {
        Edge::Left => work_area.x > bounds.x,
        Edge::Top => work_area.y > bounds.y,
        Edge::Right => work_area.x + work_area.width < bounds.x + bounds.width,
        Edge::Bottom => work_area.y + work_area.height < bounds.y + bounds.height,
    };
    Edge::ALL
        .into_iter()
        .filter(|&edge| reserved(edge) || has_hidden_taskbar(bounds, edge))
        .collect()
}

#[cfg(windows)]
fn has_hidden_taskbar(bounds: Rect, edge: Edge) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::Shell::{
        ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA, SHAppBarMessage,
    };

    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        uEdge: match edge {
            Edge::Left => ABE_LEFT,
            Edge::Top => ABE_TOP,
            Edge::Right => ABE_RIGHT,
            Edge::Bottom => ABE_BOTTOM,
        },
        rc: RECT {
            left: bounds.x,
            top: bounds.y,
            right: bounds.x + bounds.width,
            bottom: bounds.y + bounds.height,
        },
        ..Default::default()
    };
    // SAFETY: `data` is initialised and lives for the duration of the call.
    unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) != 0 }
}

#[cfg(not(windows))]
pub fn mouse_button_held() -> bool {
    false
}

#[cfg(not(windows))]
pub fn fullscreen_app_active() -> Option<bool> {
    Some(false)
}

#[cfg(not(windows))]
fn has_hidden_taskbar(_bounds: Rect, _edge: Edge) -> bool {
    false
}

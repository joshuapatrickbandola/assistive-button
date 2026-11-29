//! Global mouse tracking through a low-level hook: event-driven, so nothing runs
//! while the mouse is still. No window sits over the screen edges, and events are
//! only observed, never changed or swallowed.

use crate::edge::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorEvent {
    Move(Point),
    Down(Point),
    Up(Point),
}

/// Calls `handler` on a dedicated thread for each mouse event.
///
/// Windows silently removes hooks that respond slowly, and every mouse movement
/// on the system waits for this one, so `handler` must return quickly.
#[cfg(windows)]
pub fn watch(handler: impl FnMut(CursorEvent) + Send + 'static) {
    windows_hook::watch(Box::new(handler));
}

#[cfg(not(windows))]
pub fn watch(_handler: impl FnMut(CursorEvent) + Send + 'static) {}

#[cfg(windows)]
mod windows_hook {
    use std::cell::RefCell;
    use std::thread;

    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, MSG, MSLLHOOKSTRUCT, SetWindowsHookExW, WH_MOUSE_LL,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN,
        WM_RBUTTONUP,
    };

    use super::CursorEvent;
    use crate::report::log_error;

    type Handler = Box<dyn FnMut(CursorEvent) + Send>;

    thread_local! {
        // The hook procedure has no data argument; it runs on the thread that
        // installed it.
        static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    }

    pub fn watch(handler: Handler) {
        thread::spawn(move || {
            HANDLER.with(|slot| *slot.borrow_mut() = Some(handler));
            // SAFETY: `procedure` has the required signature. Low-level hooks
            // take no module handle and are delivered through this thread's
            // message loop, which runs for as long as the app does.
            unsafe {
                if let Err(error) = SetWindowsHookExW(WH_MOUSE_LL, Some(procedure), None, 0) {
                    log_error!("could not watch the mouse: {error}");
                    return;
                }
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {}
            }
        });
    }

    unsafe extern "system" fn procedure(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            // SAFETY: for mouse hooks with a non-negative code, `lparam` points
            // to an MSLLHOOKSTRUCT that is valid for this call.
            let data = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let point = (data.pt.x, data.pt.y);
            let event = match wparam.0 as u32 {
                WM_MOUSEMOVE => Some(CursorEvent::Move(point)),
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => Some(CursorEvent::Down(point)),
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => Some(CursorEvent::Up(point)),
                _ => None,
            };
            if let Some(event) = event {
                HANDLER.with(|slot| {
                    if let Some(handler) = slot.borrow_mut().as_mut() {
                        handler(event);
                    }
                });
            }
        }
        // SAFETY: passes the unmodified event on to the next hook.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
}

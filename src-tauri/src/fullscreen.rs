//! Notices fullscreen apps coming and going, so that the button can get out of
//! their way. Windows says when to look: nothing here polls.
//!
//! Two notices are listened for. The one the taskbar itself relies on covers a
//! window going fullscreen where it is, such as a video in a browser. A change
//! of the front window covers switching to or away from one.

use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::report::log_error;
use crate::stage::Stage;
use crate::system;

/// How long a change is given to finish before looking.
const SETTLE: Duration = Duration::from_millis(250);
/// Some apps take longer to resize, so a second look follows.
const SECOND_LOOK: Duration = Duration::from_millis(900);

/// Where the notices go. The front window hook has no room for context.
static CHANGES: OnceLock<Sender<()>> = OnceLock::new();

/// Starts listening. Send to the result when the main window receives the
/// taskbar's notice.
pub fn start(app: AppHandle, window: &WebviewWindow) -> Sender<()> {
    let (sender, changes) = mpsc::channel();
    let _ = CHANGES.set(sender.clone());
    thread::spawn(move || watch(app, changes));
    if let Err(error) = platform::listen(window) {
        log_error!("could not watch for fullscreen apps: {error}");
    }
    sender
}

/// Stops listening, as the app quits.
pub fn stop(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        platform::unlisten(&window);
    }
}

fn watch(app: AppHandle, changes: Receiver<()>) {
    let look = || {
        // Nothing is learned while one of the app's own windows is in front.
        if let Some(fullscreen) = system::fullscreen_app_active() {
            app.state::<Stage>().set_fullscreen(fullscreen);
        }
    };
    // Waits with no deadline, so it costs nothing until Windows says something.
    while changes.recv().is_ok() {
        loop {
            thread::sleep(SETTLE);
            while changes.try_recv().is_ok() {}
            look();
            match changes.recv_timeout(SECOND_LOOK) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        look();
    }
}

#[cfg(windows)]
pub mod platform {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::Shell::{ABM_NEW, ABM_REMOVE, APPBARDATA, SHAppBarMessage};
    use windows::Win32::UI::WindowsAndMessaging::{
        EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT, WM_APP,
    };

    /// The message the taskbar's notices arrive as.
    pub const NOTICE: u32 = WM_APP + 77;

    fn appbar(window: &WebviewWindow) -> tauri::Result<APPBARDATA> {
        Ok(APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: window.hwnd()?,
            uCallbackMessage: NOTICE,
            ..Default::default()
        })
    }

    /// Must be called on the UI thread, whose message loop delivers the hook.
    pub fn listen(window: &WebviewWindow) -> Result<(), String> {
        let mut data = appbar(window).map_err(|error| error.to_string())?;
        // Registered as an app bar only to be sent its notices: no position is
        // ever set, so no screen space is taken.
        // SAFETY: `data` is initialised and lives for the duration of the call.
        if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
            return Err("Windows refused the registration".into());
        }
        // SAFETY: the callback has the required signature and lives as long as
        // the program. It runs out of context, so nothing is injected elsewhere.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(front_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        // Needed for as long as the app runs; Windows removes it on exit.
        if hook.is_invalid() {
            return Err("could not follow the front window".into());
        }
        Ok(())
    }

    pub fn unlisten(window: &WebviewWindow) {
        if let Ok(mut data) = appbar(window) {
            // SAFETY: as above.
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
        }
    }

    unsafe extern "system" fn front_changed(
        _hook: HWINEVENTHOOK,
        _event: u32,
        _window: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if let Some(changes) = super::CHANGES.get() {
            let _ = changes.send(());
        }
    }
}

#[cfg(not(windows))]
pub mod platform {
    use tauri::WebviewWindow;

    pub fn listen(_window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    pub fn unlisten(_window: &WebviewWindow) {}
}

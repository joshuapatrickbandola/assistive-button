//! Screen capture. A screenshot grabs one frame of the button's monitor with
//! this app's windows left out. The result is saved, copied and announced in a
//! toast.

mod grab;
mod picture;
mod platform;
mod popup;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::edge::Rect;
use crate::stage::Stage;
use picture::Picture;

/// Time for Windows to apply a change to what captures can see.
const EXCLUDE_SETTLE: Duration = Duration::from_millis(80);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    title: String,
    detail: String,
    /// Whether there is a file to open or show.
    has_file: bool,
}

#[derive(Default)]
struct Inner {
    busy: bool,
    toast: Toast,
    /// The only file the toast can open: the UI never passes paths in.
    last_saved: Option<PathBuf>,
}

#[derive(Default)]
pub struct Captures(Mutex<Inner>);

impl Captures {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// `folder` if given, otherwise `Pictures\AssistiveButton`.
fn target_folder(app: &AppHandle, folder: &str) -> Result<PathBuf, String> {
    if !folder.trim().is_empty() {
        return Ok(PathBuf::from(folder.trim()));
    }
    let pictures = app
        .path()
        .picture_dir()
        .map_err(|error| error.to_string())?;
    Ok(pictures.join("AssistiveButton"))
}

fn show_toast(app: &AppHandle, monitor: Rect, toast: Toast) {
    app.state::<Captures>().lock().toast = toast;
    if let Err(error) = popup::toast(app, monitor) {
        eprintln!("could not show the toast: {error}");
    }
}

fn report_failure(app: &AppHandle, monitor: Rect, error: String) {
    eprintln!("capture failed: {error}");
    show_toast(
        app,
        monitor,
        Toast {
            title: "Capture failed".into(),
            detail: error,
            has_file: false,
        },
    );
}

/// Saves the picture, copies it and says how that went.
fn finish(app: &AppHandle, picture: Picture, monitor: Rect, folder: PathBuf) {
    let stem = picture::file_stem("Screenshot", platform::local_time());
    let saved = picture.save(&folder, &stem);
    let copied = arboard::Clipboard::new().and_then(|mut clipboard| {
        clipboard.set_image(arboard::ImageData {
            width: picture.width as usize,
            height: picture.height as usize,
            bytes: picture.pixels.into(),
        })
    });
    let title = match (&saved, &copied) {
        (Ok(_), Ok(())) => "Screenshot saved and copied",
        (Ok(_), Err(_)) => "Screenshot saved, but not copied",
        (Err(_), Ok(())) => "Screenshot copied, but not saved",
        (Err(_), Err(_)) => "Capture failed",
    };
    let detail = match &saved {
        Ok(path) => path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        Err(error) => error.to_string(),
    };
    app.state::<Captures>().lock().last_saved = saved.as_ref().ok().cloned();
    show_toast(
        app,
        monitor,
        Toast {
            title: title.into(),
            detail,
            has_file: saved.is_ok(),
        },
    );
}

/// One frame of the monitor, without this app's windows in it.
fn grab_without_button(app: &AppHandle, handle: isize) -> Result<Picture, String> {
    popup::close_all(app, popup::TOAST);
    let overlay = app.get_webview_window("main");
    let exclude = |hidden| {
        if let Some(window) = &overlay {
            let _ = platform::exclude_from_capture(window, hidden);
        }
    };
    exclude(true);
    thread::sleep(EXCLUDE_SETTLE);
    let picture = grab::monitor(handle);
    // Visible to other apps' captures again, whatever happened.
    exclude(false);
    picture
}

/// Runs off the UI thread: creating windows from it would deadlock.
#[tauri::command]
pub async fn capture_screenshot(app: AppHandle, folder: String) -> Result<(), String> {
    {
        let captures = app.state::<Captures>();
        let mut inner = captures.lock();
        if inner.busy {
            return Ok(());
        }
        inner.busy = true;
    }
    let point = app.state::<Stage>().button_center().or_else(|| {
        let cursor = app.cursor_position().ok()?;
        Some((cursor.x as i32, cursor.y as i32))
    });
    let Some((handle, monitor)) = platform::monitor_at(point.unwrap_or((0, 0))) else {
        app.state::<Captures>().lock().busy = false;
        return Err("no monitor to capture".into());
    };
    let outcome = target_folder(&app, &folder).and_then(|folder| {
        let picture = grab_without_button(&app, handle)?;
        finish(&app, picture, monitor, folder);
        Ok(())
    });
    app.state::<Captures>().lock().busy = false;
    if let Err(error) = &outcome {
        report_failure(&app, monitor, error.clone());
    }
    outcome
}

/// The calling popup has drawn itself.
#[tauri::command]
pub fn popup_ready(window: WebviewWindow) -> Result<(), String> {
    window.show().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toast_content(captures: State<'_, Captures>) -> Toast {
    captures.lock().toast.clone()
}

/// Opens the last capture, or shows it in its folder.
#[tauri::command]
pub fn toast_action(app: AppHandle, reveal: bool) -> Result<(), String> {
    let path = app.state::<Captures>().lock().last_saved.clone();
    popup::close_all(&app, popup::TOAST);
    let path = path.ok_or("there is no saved capture")?;
    let result = if reveal {
        platform::show_in_folder(&path)
    } else {
        platform::open_file(&path)
    };
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toast_close(app: AppHandle) {
    popup::close_all(&app, popup::TOAST);
}

//! Screen capture. A screenshot grabs one frame of the button's monitor with
//! this app's windows left out. For a region, the user then picks it on that
//! frozen frame. The result is saved, copied and announced in a toast. While
//! the screen is recorded, the button is left out of the video and shows it.

mod audio;
mod color;
mod grab;
mod mixer;
mod ocr;
pub(crate) mod picture;
mod platform;
mod record;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, WindowEvent};

use crate::edge::Rect;
use crate::popup;
use crate::report::log_error;
use crate::stage::Stage;
use crate::system;
use picture::Picture;

pub(crate) use platform::local_time;

/// Time for Windows to apply a change to what captures can see.
const EXCLUDE_SETTLE: Duration = Duration::from_millis(80);
/// Keeps the button out while a region is being chosen.
const SELECTING: &str = "selecting";
/// A selector that has not appeared by now never will.
const SELECTOR_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Full,
    Region,
}

/// What the chosen region is for.
enum Purpose {
    Screenshot,
    Recording {
        /// `HMONITOR` of the monitor to record.
        handle: isize,
        options: record::Options,
    },
    Color {
        format: color::Format,
    },
    Text {
        language: String,
    },
}

/// A tool that works on something picked from the frozen screen.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Tool {
    /// Copy a pixel's colour.
    Color { format: color::Format },
    /// Copy the text inside a region.
    Text { language: String },
}

impl Tool {
    fn purpose(self) -> Purpose {
        match self {
            Tool::Color { format } => Purpose::Color { format },
            Tool::Text { language } => Purpose::Text { language },
        }
    }
}

/// A frozen frame waiting for the user to pick a region.
struct Pending {
    picture: Picture,
    monitor: Rect,
    folder: PathBuf,
    previous_focus: isize,
    purpose: Purpose,
}

const TOAST_SECONDS: u32 = 6;
/// Messages that are not about something the user just did stay longer.
const NOTICE_SECONDS: u32 = 20;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    title: String,
    detail: String,
    /// Whether there is a file to open or show.
    has_file: bool,
    /// How long it stays, in seconds.
    seconds: u32,
}

#[derive(Default)]
struct Inner {
    busy: bool,
    pending: Option<Pending>,
    toast: Toast,
    /// The only file the toast can open: the UI never passes paths in.
    last_saved: Option<PathBuf>,
    /// Set to end the running recording.
    stop_recording: Option<Arc<AtomicBool>>,
}

#[derive(Default)]
pub struct Captures(Mutex<Inner>);

impl Captures {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// The chosen part, in pixels of the frozen frame.
#[derive(Debug, Deserialize)]
pub struct Selection {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// `folder` if given, otherwise `Pictures\AssistiveButton`.
pub fn target_folder(app: &AppHandle, folder: &str) -> Result<PathBuf, String> {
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
        log_error!("could not show the toast: {error}");
    }
}

fn report_failure(app: &AppHandle, monitor: Rect, error: String) {
    log_error!("capture failed: {error}");
    show_toast(
        app,
        monitor,
        Toast {
            title: "Capture failed".into(),
            detail: error,
            has_file: false,
            seconds: TOAST_SECONDS,
        },
    );
}

/// A toast from elsewhere in the app, beside the button's monitor.
pub fn notify(app: &AppHandle, title: &str, detail: &str) {
    let point = app.state::<Stage>().button_center().or_else(|| {
        let cursor = app.cursor_position().ok()?;
        Some((cursor.x as i32, cursor.y as i32))
    });
    if let Some((_, monitor)) = platform::monitor_at(point.unwrap_or((0, 0))) {
        show_toast(
            app,
            monitor,
            Toast {
                title: title.into(),
                detail: detail.into(),
                has_file: false,
                seconds: NOTICE_SECONDS,
            },
        );
    }
}

/// What to tell the user when nothing can be written to the save folder. The
/// system's own words, which can mislead, go to the log.
fn unusable_folder(error: &std::io::Error) -> String {
    log_error!("could not use the save folder: {error}");
    "The save folder can't be used. Choose another in Settings.".into()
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
        Err(error) => unusable_folder(error),
    };
    app.state::<Captures>().lock().last_saved = saved.as_ref().ok().cloned();
    show_toast(
        app,
        monitor,
        Toast {
            title: title.into(),
            detail,
            has_file: saved.is_ok(),
            seconds: TOAST_SECONDS,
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

/// Opens the selector over the frozen frame.
fn select_region(app: &AppHandle, pending: Pending) -> Result<(), String> {
    let monitor = pending.monitor;
    app.state::<Captures>().lock().pending = Some(pending);
    app.state::<Stage>().hold(SELECTING, true);
    let window = popup::selector(app, monitor).map_err(|error| error.to_string())?;

    let handle = app.clone();
    window.on_window_event(move |event| match event {
        // Closed some other way, such as Alt+F4.
        WindowEvent::Destroyed => abandon(&handle),
        // Switching to another app cancels.
        WindowEvent::Focused(false) => cancel_if_left(&handle),
        _ => {}
    });
    let handle = app.clone();
    thread::spawn(move || {
        thread::sleep(SELECTOR_TIMEOUT);
        if !window.is_visible().unwrap_or(true) {
            log_error!("the region selector did not load");
            popup::close_all(&handle, popup::SELECTOR);
        }
    });
    Ok(())
}

fn abandon(app: &AppHandle) {
    {
        let captures = app.state::<Captures>();
        let mut inner = captures.lock();
        // A finished selection has already taken the frame and manages `busy` itself.
        if inner.pending.take().is_none() {
            return;
        }
        inner.busy = false;
    }
    app.state::<Stage>().hold(SELECTING, false);
}

fn cancel_if_left(app: &AppHandle) {
    if popup::focus_left_app(app) {
        popup::close_all(app, popup::SELECTOR);
        abandon(app);
    }
}

/// Runs off the UI thread: creating windows from it would deadlock.
#[tauri::command]
pub async fn capture_screenshot(app: AppHandle, mode: Mode, folder: String) -> Result<(), String> {
    let Some((handle, monitor)) = claim_monitor(&app)? else {
        return Ok(());
    };
    let previous_focus = system::foreground_window();
    let result = target_folder(&app, &folder)
        .and_then(|folder| Ok((grab_without_button(&app, handle)?, folder)));
    let outcome = match result {
        Ok((picture, folder)) => match mode {
            Mode::Full => {
                finish(&app, picture, monitor, folder);
                Ok(())
            }
            Mode::Region => {
                let pending = Pending {
                    picture,
                    monitor,
                    folder,
                    previous_focus,
                    purpose: Purpose::Screenshot,
                };
                // Stays busy until the selector reports back.
                match select_region(&app, pending) {
                    Ok(()) => return Ok(()),
                    Err(error) => Err(error),
                }
            }
        },
        Err(error) => Err(error),
    };
    {
        let captures = app.state::<Captures>();
        let mut inner = captures.lock();
        inner.pending = None;
        inner.busy = false;
    }
    if let Err(error) = outcome {
        // A selector that could not open must not leave the button held out.
        app.state::<Stage>().hold(SELECTING, false);
        report_failure(&app, monitor, error);
    }
    // Reported here, so the menu does not report it a second time.
    Ok(())
}

/// The frozen frame: width and height as little-endian `u32`s, then RGBA pixels.
#[tauri::command]
pub fn selector_image(captures: State<'_, Captures>) -> Result<tauri::ipc::Response, String> {
    let inner = captures.lock();
    let picture = &inner
        .pending
        .as_ref()
        .ok_or("there is no capture waiting")?
        .picture;
    let mut bytes = Vec::with_capacity(8 + picture.pixels.len());
    bytes.extend_from_slice(&picture.width.to_le_bytes());
    bytes.extend_from_slice(&picture.height.to_le_bytes());
    bytes.extend_from_slice(&picture.pixels);
    Ok(tauri::ipc::Response::new(bytes))
}

/// What the open selector is picking, which decides how it looks and behaves.
#[tauri::command]
pub fn selector_purpose(captures: State<'_, Captures>) -> &'static str {
    match captures.lock().pending.as_ref().map(|p| &p.purpose) {
        Some(Purpose::Recording { .. }) => "recording",
        Some(Purpose::Color { .. }) => "color",
        Some(Purpose::Text { .. }) => "text",
        Some(Purpose::Screenshot) | None => "screenshot",
    }
}

/// The user picked a region, or cancelled with `None`.
#[tauri::command]
pub async fn selector_done(app: AppHandle, selection: Option<Selection>) {
    let Some(pending) = app.state::<Captures>().lock().pending.take() else {
        return;
    };
    // While we still have the foreground, we may hand it back.
    system::activate_window(pending.previous_focus);
    popup::close_all(&app, popup::SELECTOR);
    match (selection, pending.purpose) {
        (Some(s), Purpose::Screenshot) => {
            if let Some(part) = pending.picture.crop(s.x, s.y, s.width, s.height) {
                finish(&app, part, pending.monitor, pending.folder);
            }
            app.state::<Captures>().lock().busy = false;
        }
        (Some(s), Purpose::Recording { handle, options }) => {
            // The frame's pixels are the monitor's own.
            let area = Rect {
                x: s.x,
                y: s.y,
                width: s.width as i32,
                height: s.height as i32,
            };
            match recording_job(handle, pending.monitor, area, &pending.folder, options) {
                // Stays busy until the recording ends.
                Ok(job) => start_recording(app.clone(), job, pending.monitor),
                Err(error) => {
                    app.state::<Captures>().lock().busy = false;
                    report_failure(&app, pending.monitor, error);
                }
            }
        }
        (Some(s), Purpose::Color { format }) => {
            if let Some(color) = color::Color::at(&pending.picture, s.x, s.y) {
                finish_color(&app, color, format, pending.monitor);
            }
            app.state::<Captures>().lock().busy = false;
        }
        (Some(s), Purpose::Text { language }) => {
            if let Some(part) = pending.picture.crop(s.x, s.y, s.width, s.height) {
                finish_text(&app, part, language, pending.monitor);
            }
            app.state::<Captures>().lock().busy = false;
        }
        (None, _) => app.state::<Captures>().lock().busy = false,
    }
    // A recording holds the button out by itself.
    app.state::<Stage>().hold(SELECTING, false);
}

/// Puts text on the clipboard.
fn copy_text(text: &str) -> Result<(), arboard::Error> {
    arboard::Clipboard::new()?.set_text(text)
}

/// A toast about something that is not a file.
fn announce(app: &AppHandle, monitor: Rect, title: String, detail: String) {
    show_toast(
        app,
        monitor,
        Toast {
            title,
            detail,
            has_file: false,
            seconds: TOAST_SECONDS,
        },
    );
}

fn finish_color(app: &AppHandle, color: color::Color, format: color::Format, monitor: Rect) {
    let copied = color.write(format);
    let title = match copy_text(&copied) {
        Ok(()) => format!("Copied {copied}"),
        Err(error) => {
            log_error!("could not copy the colour: {error}");
            "Colour picked, but not copied".into()
        }
    };
    let detail = format!("{}   {}", color.hex(), color.rgb());
    announce(app, monitor, title, detail);
}

/// Reads the text in `part`, copies it and shows how it starts.
fn finish_text(app: &AppHandle, part: Picture, language: String, monitor: Rect) {
    // On a thread of its own, set up for the Windows recognition calls.
    let result = thread::spawn(move || {
        wasapi::initialize_mta()
            .ok()
            .map_err(|error| error.to_string())?;
        ocr::read(&part, &language)
    })
    .join()
    .unwrap_or_else(|_| Err("text recognition failed".into()));
    let (title, detail) = match result {
        Ok(text) if text.trim().is_empty() => {
            ("No text found".into(), "The clipboard is unchanged.".into())
        }
        Ok(text) => match copy_text(&text) {
            Ok(()) => ("Text copied".into(), ocr::preview(&text)),
            Err(error) => ("Text read, but not copied".into(), error.to_string()),
        },
        Err(error) => ("Could not read the text".into(), error),
    };
    announce(app, monitor, title, detail);
}

/// Whether text recognition works here.
/// The languages text from screen can be set to.
#[tauri::command]
pub async fn ocr_languages() -> Vec<ocr::Choice> {
    ocr::languages()
}

#[tauri::command]
pub async fn ocr_available() -> bool {
    thread::spawn(|| wasapi::initialize_mta().ok().is_ok() && ocr::available())
        .join()
        .unwrap_or(false)
}

/// Freezes the button's monitor for the user to pick something on it.
#[tauri::command]
pub async fn capture_tool(app: AppHandle, tool: Tool) -> Result<(), String> {
    let Some((handle, monitor)) = claim_monitor(&app)? else {
        return Ok(());
    };
    let previous_focus = system::foreground_window();
    let result = grab_without_button(&app, handle).and_then(|picture| {
        let pending = Pending {
            picture,
            monitor,
            folder: PathBuf::new(),
            previous_focus,
            purpose: tool.purpose(),
        };
        // Stays busy until the selector reports back.
        select_region(&app, pending)
    });
    if let Err(error) = &result {
        {
            let captures = app.state::<Captures>();
            let mut inner = captures.lock();
            inner.pending = None;
            inner.busy = false;
        }
        app.state::<Stage>().hold(SELECTING, false);
        report_failure(&app, monitor, error.clone());
    }
    // Reported here, so the menu does not report it a second time.
    Ok(())
}

/// Ends the screen recording, if one is running.
pub fn stop_recording(app: &AppHandle) {
    if let Some(stop) = &app.state::<Captures>().lock().stop_recording {
        stop.store(true, Ordering::Relaxed);
    }
}

/// True from the start of a recording until its file is complete.
pub fn is_recording(app: &AppHandle) -> bool {
    app.state::<Captures>().lock().stop_recording.is_some()
}

fn set_excluded(app: &AppHandle, hidden: bool) {
    if let Some(overlay) = app.get_webview_window("main") {
        let _ = platform::exclude_from_capture(&overlay, hidden);
    }
}

/// Records in the background until stopped. The app stays busy until then.
fn start_recording(app: AppHandle, job: record::Job, monitor: Rect) {
    let stop = Arc::new(AtomicBool::new(false));
    app.state::<Captures>().lock().stop_recording = Some(stop.clone());
    popup::close_all(&app, popup::TOAST);
    // The button shows the recording on screen, but is never part of it.
    set_excluded(&app, true);
    thread::spawn(move || {
        let path = job.path.clone();
        let handle = app.clone();
        let result = record::run(job, &stop, move || {
            handle.state::<Stage>().set_recording(true);
        });
        app.state::<Stage>().set_recording(false);
        set_excluded(&app, false);
        {
            let captures = app.state::<Captures>();
            let mut inner = captures.lock();
            inner.stop_recording = None;
            inner.busy = false;
        }
        match result {
            Ok(summary) => announce_recording(&app, monitor, path, summary),
            Err(error) => {
                record::remove_if_empty(&path);
                report_failure(&app, monitor, error);
            }
        }
    });
}

fn announce_recording(app: &AppHandle, monitor: Rect, path: PathBuf, summary: record::Summary) {
    let seconds = summary.duration.as_secs();
    let title = if summary.missing_audio.is_empty() {
        format!("Recording saved ({}:{:02})", seconds / 60, seconds % 60)
    } else {
        format!("Saved without {}", summary.missing_audio.join(" and "))
    };
    let detail = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    app.state::<Captures>().lock().last_saved = Some(path);
    show_toast(
        app,
        monitor,
        Toast {
            title,
            detail,
            has_file: true,
            seconds: TOAST_SECONDS,
        },
    );
}

/// Reserves the file and describes the recording of `area` of a monitor.
fn recording_job(
    handle: isize,
    monitor: Rect,
    area: Rect,
    folder: &std::path::Path,
    options: record::Options,
) -> Result<record::Job, String> {
    let area = record::video_area(area, monitor.width as u32, monitor.height as u32)
        .ok_or("that area is too small to record")?;
    let stem = picture::file_stem("Recording", platform::local_time());
    let (path, _) =
        picture::new_file(folder, &stem, "mp4").map_err(|error| unusable_folder(&error))?;
    Ok(record::Job {
        monitor: handle,
        area,
        options,
        path,
    })
}

/// Starts recording the button's monitor, or a region of it.
#[tauri::command]
pub async fn record_start(
    app: AppHandle,
    mode: Mode,
    folder: String,
    options: record::Options,
) -> Result<(), String> {
    let Some((handle, monitor)) = claim_monitor(&app)? else {
        return Ok(());
    };
    let result = target_folder(&app, &folder).and_then(|folder| match mode {
        Mode::Full => {
            let whole = Rect {
                x: 0,
                y: 0,
                width: monitor.width,
                height: monitor.height,
            };
            let job = recording_job(handle, monitor, whole, &folder, options)?;
            start_recording(app.clone(), job, monitor);
            Ok(())
        }
        Mode::Region => {
            let previous_focus = system::foreground_window();
            let pending = Pending {
                picture: grab_without_button(&app, handle)?,
                monitor,
                folder,
                previous_focus,
                purpose: Purpose::Recording { handle, options },
            };
            select_region(&app, pending)
        }
    });
    if let Err(error) = &result {
        {
            let captures = app.state::<Captures>();
            let mut inner = captures.lock();
            inner.pending = None;
            inner.busy = false;
        }
        app.state::<Stage>().hold(SELECTING, false);
        report_failure(&app, monitor, error.clone());
    }
    // Reported here, so the menu does not report it a second time.
    Ok(())
}

/// Marks the app busy and finds the button's monitor. `None` if a capture or
/// recording is already under way.
fn claim_monitor(app: &AppHandle) -> Result<Option<(isize, Rect)>, String> {
    {
        let captures = app.state::<Captures>();
        let mut inner = captures.lock();
        if inner.busy {
            return Ok(None);
        }
        inner.busy = true;
    }
    let point = app.state::<Stage>().button_center().or_else(|| {
        let cursor = app.cursor_position().ok()?;
        Some((cursor.x as i32, cursor.y as i32))
    });
    match platform::monitor_at(point.unwrap_or((0, 0))) {
        Some(found) => Ok(Some(found)),
        None => {
            app.state::<Captures>().lock().busy = false;
            Err("no monitor to capture".into())
        }
    }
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

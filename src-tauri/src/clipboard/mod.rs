//! Clipboard history. It is off unless the settings turn it on, and what it
//! remembers stays in memory: quitting the app forgets all of it.
//!
//! Windows says when something is copied; nothing here polls. A worker thread
//! reads the copy, so that compressing a large picture never stalls the button.

mod history;
mod platform;

use std::borrow::Cow;
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager};

use crate::capture::picture::Picture;
use crate::report::log_error;
use history::{Content, History, Item, key_of};

/// A larger picture is left out: about a 5K screen.
const MOST_PIXELS: usize = 16_000_000;
/// So is one that is still larger than this once compressed.
const LARGEST_PNG: usize = 10 * 1024 * 1024;
const THUMBNAIL: (u32, u32) = (240, 64);
/// How much of a text the list is sent.
const PREVIEW_LENGTH: usize = 200;
/// Some apps fill the clipboard in several steps.
const SETTLE: Duration = Duration::from_millis(150);
const RETRY: Duration = Duration::from_millis(80);
const ATTEMPTS: u32 = 4;

/// What an app says about whether its copy may be remembered.
#[derive(Debug, Default, Clone, Copy)]
pub struct Marks {
    hidden_from_monitors: bool,
    ignore_viewers: bool,
    can_include: Option<u32>,
}

impl Marks {
    fn allows_history(self) -> bool {
        !self.hidden_from_monitors && !self.ignore_viewers && self.can_include != Some(0)
    }
}

#[derive(Default)]
struct Inner {
    enabled: bool,
    history: History,
    /// The clipboard as this module last left it, which is not a new copy.
    own_write: u32,
}

#[derive(Default)]
pub struct Clipboard(Mutex<Inner>);

impl Clipboard {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// Starts the worker. Send to it whenever the clipboard has changed.
pub fn start(app: AppHandle) -> Sender<()> {
    let (sender, changes) = mpsc::channel();
    thread::spawn(move || watch(app, changes));
    sender
}

fn watch(app: AppHandle, changes: Receiver<()>) {
    // Waits with no deadline, so it costs nothing until something is copied.
    while changes.recv().is_ok() {
        thread::sleep(SETTLE);
        while changes.try_recv().is_ok() {}
        remember(&app);
    }
}

/// Adds what is on the clipboard to the history, if it may be remembered.
fn remember(app: &AppHandle) {
    let state = app.state::<Clipboard>();
    {
        let inner = state.lock();
        if !inner.enabled || inner.own_write == platform::sequence() {
            return;
        }
    }
    let Some((key, copy)) = read_allowed() else {
        return;
    };
    let content = match copy {
        Copy::Text(text) => Content::Text(text),
        Copy::Image(picture) => {
            // A repeat only moves, so it need not be compressed again.
            let mut inner = state.lock();
            if inner.enabled && inner.history.promote(key) {
                drop(inner);
                announce(app);
                return;
            }
            drop(inner);
            match compress(&picture) {
                Some(content) => content,
                None => return,
            }
        }
    };
    let mut inner = state.lock();
    // It may have been turned off while the copy was being read.
    if inner.enabled && inner.history.add(key, content) {
        drop(inner);
        announce(app);
    }
}

/// Tells an open list to reload. The event carries none of the contents.
fn announce(app: &AppHandle) {
    let _ = app.emit("clipboard-changed", ());
}

enum Copy {
    Text(String),
    Image(Picture),
}

/// What is on the clipboard, unless it is marked as not to be remembered. The
/// marks are checked before anything is read, and the result is only used if
/// the clipboard did not change in between.
fn read_allowed() -> Option<(u64, Copy)> {
    for _ in 0..ATTEMPTS {
        let before = platform::sequence();
        let Some(marks) = platform::marks() else {
            thread::sleep(RETRY);
            continue;
        };
        if !marks.allows_history() {
            return None;
        }
        match read() {
            // Apps that fill in the data only when asked change the number
            // once; the next attempt then finds it steady.
            Ok(copy) if platform::sequence() == before => return copy,
            Ok(_) => {}
            Err(arboard::Error::ClipboardOccupied) => thread::sleep(RETRY),
            Err(error) => {
                log_error!("could not read the clipboard: {error}");
                return None;
            }
        }
    }
    None
}

/// Text if there is any, otherwise a picture. Anything else, such as files, is
/// `None`.
fn read() -> Result<Option<(u64, Copy)>, arboard::Error> {
    let mut clipboard = arboard::Clipboard::new()?;
    match clipboard.get_text() {
        Ok(text) if history::is_worth_keeping(&text) => {
            return Ok(Some((key_of(&text), Copy::Text(text))));
        }
        Ok(_) => return Ok(None),
        Err(arboard::Error::ContentNotAvailable) => {}
        Err(error) => return Err(error),
    }
    let image = match clipboard.get_image() {
        Ok(image) => image,
        Err(arboard::Error::ContentNotAvailable) => return Ok(None),
        Err(error) => return Err(error),
    };
    let pixels = image.width.saturating_mul(image.height);
    if pixels == 0 || pixels > MOST_PIXELS || image.bytes.len() != pixels * 4 {
        return Ok(None);
    }
    let picture = Picture {
        width: image.width as u32,
        height: image.height as u32,
        pixels: image.bytes.into_owned(),
    };
    let key = key_of((picture.width, picture.height, &picture.pixels));
    Ok(Some((key, Copy::Image(picture))))
}

fn compress(picture: &Picture) -> Option<Content> {
    let png = picture.to_png().ok()?;
    if png.len() > LARGEST_PNG {
        return None;
    }
    let thumbnail = picture.shrunk_to(THUMBNAIL.0, THUMBNAIL.1).to_png().ok()?;
    Some(Content::Image {
        png,
        thumbnail,
        width: picture.width,
        height: picture.height,
    })
}

fn decode(png: &[u8]) -> Result<Picture, png::DecodingError> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or(png::DecodingError::LimitsExceeded)?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    Ok(Picture {
        width: info.width,
        height: info.height,
        pixels,
    })
}

/// Turns the history on or off. Turning it off forgets everything in it.
#[tauri::command]
pub fn clipboard_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or("main window is missing")?
        .hwnd()
        .map_err(|error| error.to_string())?;
    let state = app.state::<Clipboard>();
    let mut inner = state.lock();
    if inner.enabled != enabled {
        platform::listen(window, enabled).map_err(|error| error.to_string())?;
        inner.enabled = enabled;
    }
    if !enabled {
        inner.history.clear();
    }
    Ok(())
}

#[tauri::command]
pub fn clipboard_enabled(app: AppHandle) -> bool {
    app.state::<Clipboard>().lock().enabled
}

/// One row of the list.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Row {
    Text { id: u64, preview: String },
    Image { id: u64, width: u32, height: u32 },
}

/// The start of a text on one line.
fn preview(text: &str) -> String {
    let mut line = String::new();
    let words = text.split_whitespace();
    for (index, word) in words.enumerate() {
        if index > 0 {
            line.push(' ');
        }
        line.extend(word.chars().take(PREVIEW_LENGTH));
        if line.chars().count() >= PREVIEW_LENGTH {
            break;
        }
    }
    line.chars().take(PREVIEW_LENGTH).collect()
}

fn row(item: &Item) -> Row {
    match &item.content {
        Content::Text(text) => Row::Text {
            id: item.id,
            preview: preview(text),
        },
        Content::Image { width, height, .. } => Row::Image {
            id: item.id,
            width: *width,
            height: *height,
        },
    }
}

#[tauri::command]
pub fn clipboard_items(app: AppHandle) -> Vec<Row> {
    app.state::<Clipboard>()
        .lock()
        .history
        .items()
        .map(row)
        .collect()
}

/// The small PNG of an image in the list.
#[tauri::command]
pub fn clipboard_thumbnail(app: AppHandle, id: u64) -> Result<Response, String> {
    match app.state::<Clipboard>().lock().history.get(id) {
        Some(Item {
            content: Content::Image { thumbnail, .. },
            ..
        }) => Ok(Response::new(thumbnail.clone())),
        _ => Err("that picture is no longer in the history".into()),
    }
}

/// Puts an item back on the clipboard and moves it to the top. Runs off the UI
/// thread, as unpacking a large picture takes a moment.
#[tauri::command]
pub async fn clipboard_copy(app: AppHandle, id: u64) -> Result<(), String> {
    const GONE: &str = "that item is no longer in the history";
    let state = app.state::<Clipboard>();
    let content = state.lock().history.get(id).map(|i| i.content.clone());
    let picture = match &content {
        None => return Err(GONE.into()),
        Some(Content::Image { png, .. }) => Some(decode(png).map_err(|error| error.to_string())?),
        Some(Content::Text(_)) => None,
    };
    {
        // Held while writing, so the worker cannot mistake this for a new copy.
        let mut inner = state.lock();
        let mut clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
        match (content, picture) {
            (Some(Content::Text(text)), _) => clipboard.set_text(text),
            (_, Some(picture)) => clipboard.set_image(arboard::ImageData {
                width: picture.width as usize,
                height: picture.height as usize,
                bytes: Cow::Owned(picture.pixels),
            }),
            _ => return Err(GONE.into()),
        }
        .map_err(|error| error.to_string())?;
        drop(clipboard);
        inner.own_write = platform::sequence();
        inner.history.move_to_top(id);
    }
    announce(&app);
    Ok(())
}

#[tauri::command]
pub fn clipboard_clear(app: AppHandle) {
    app.state::<Clipboard>().lock().history.clear();
    announce(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_mark_against_history_is_honoured() {
        let plain = Marks::default();
        assert!(plain.allows_history());
        assert!(
            Marks {
                can_include: Some(1),
                ..plain
            }
            .allows_history()
        );
        assert!(
            !Marks {
                can_include: Some(0),
                ..plain
            }
            .allows_history()
        );
        assert!(
            !Marks {
                hidden_from_monitors: true,
                ..plain
            }
            .allows_history()
        );
        assert!(
            !Marks {
                ignore_viewers: true,
                can_include: Some(1),
                ..plain
            }
            .allows_history()
        );
    }

    #[test]
    fn a_preview_is_the_start_of_the_text_on_one_line() {
        assert_eq!(preview("  one\r\n\ttwo   three "), "one two three");
        let long = "안녕 ".repeat(500);
        assert_eq!(preview(&long).chars().count(), PREVIEW_LENGTH);
        let unbroken = "x".repeat(5000);
        assert_eq!(preview(&unbroken).len(), PREVIEW_LENGTH);
    }

    #[test]
    fn a_picture_survives_being_compressed() {
        let picture = Picture {
            width: 300,
            height: 200,
            pixels: (0..300 * 200 * 4).map(|i| (i % 251) as u8).collect(),
        };
        let Some(Content::Image {
            png,
            thumbnail,
            width,
            height,
        }) = compress(&picture)
        else {
            panic!("not an image");
        };
        assert_eq!((width, height), (300, 200));
        assert!(decode(&png).unwrap() == picture);
        let small = decode(&thumbnail).unwrap();
        assert_eq!((small.width, small.height), (96, 64));
    }
}

//! The quick note: one piece of plain text, saved in the app's data folder.
//!
//! The panel hands over every change at once and the saving happens here, so
//! closing the panel cannot lose what was typed. The file is written shortly
//! after typing pauses, and again when the panel closes.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::report::log_error;

const FILE: &str = "quick-note.txt";
const PAUSE: Duration = Duration::from_millis(400);
/// Far more than a scratchpad needs, and small enough to rewrite freely.
const LARGEST: usize = 1_000_000;

#[derive(Default)]
struct Inner {
    /// Text that has not reached the file yet.
    unsaved: Option<String>,
    /// Bumped by every change, so only the last of a burst saves.
    change: u64,
}

#[derive(Default)]
pub struct Note(Mutex<Inner>);

impl Note {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

#[derive(Debug, Clone, Serialize)]
struct Saved {
    /// Why the note could not be saved, if it could not.
    error: Option<String>,
}

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(folder.join(FILE))
}

/// The saved text, or empty if there is no note yet. Any other failure is an
/// error, so that an unreadable note is never overwritten with an empty one.
fn read(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// Writes through a temporary file, so a crash cannot leave half a note.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

/// Saves anything not yet in the file. Safe to call at any time.
pub fn flush(app: &AppHandle) {
    let note = app.state::<Note>();
    // Held while writing, so two saves can never run over each other.
    let mut inner = note.lock();
    let Some(text) = inner.unsaved.take() else {
        return;
    };
    let result = path(app).and_then(|path| write(&path, &text).map_err(|error| error.to_string()));
    let error = result.err();
    if let Some(error) = &error {
        log_error!("could not save the note: {error}");
        // Kept, to be tried again at the next change or when the panel closes.
        inner.unsaved = Some(text);
    }
    let _ = app.emit("note-saved", Saved { error });
}

#[tauri::command]
pub fn note_load(app: AppHandle) -> Result<String, String> {
    if let Some(text) = app.state::<Note>().lock().unsaved.clone() {
        return Ok(text);
    }
    read(&path(&app)?).map_err(|error| error.to_string())
}

/// Takes the note as it is now.
#[tauri::command]
pub fn note_update(app: AppHandle, text: String) -> Result<(), String> {
    if text.len() > LARGEST {
        return Err("the note is too long to save".into());
    }
    let change = {
        let note = app.state::<Note>();
        let mut inner = note.lock();
        inner.unsaved = Some(text);
        inner.change += 1;
        inner.change
    };
    thread::spawn(move || {
        thread::sleep(PAUSE);
        let latest = app.state::<Note>().lock().change == change;
        if latest {
            flush(&app);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_survives_a_round_trip_and_a_missing_one_is_empty() {
        let folder = std::env::temp_dir().join(format!("ab-note-{}", std::process::id()));
        let file = folder.join("deeper").join(FILE);
        assert_eq!(read(&file).unwrap(), "");
        let text = "héllo 안녕\r\nsecond line";
        write(&file, text).unwrap();
        write(&file, text).unwrap();
        assert_eq!(read(&file).unwrap(), text);
        write(&file, "").unwrap();
        assert_eq!(read(&file).unwrap(), "");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_unreadable_note_is_an_error_rather_than_empty() {
        let folder = std::env::temp_dir().join(format!("ab-note-bad-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join(FILE);
        // Not text.
        fs::write(&file, [0xff, 0xfe, 0xfd]).unwrap();
        assert!(read(&file).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}

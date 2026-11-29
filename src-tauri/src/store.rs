//! The settings file. This only keeps a JSON object safe; what the settings
//! mean, and their defaults, are the UI's business (`src/settings-schema.ts`).

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::capture;
use crate::report::log_error;

const FILE: &str = "settings.json";
/// Far more than the settings can need.
const LARGEST: usize = 1_000_000;

/// What was found at startup, or when first asked.
#[derive(Debug)]
enum Found {
    Settings(Value),
    Nothing,
    /// The file was not usable and has been set aside under this name.
    SetAside(PathBuf),
    /// The file could not be read, so it must not be written over.
    Unreadable(String),
}

fn read(path: &Path) -> Found {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Found::Nothing,
        Err(error) => return Found::Unreadable(error.to_string()),
    };
    // Editors on Windows may start the file with a byte order mark.
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    match serde_json::from_slice::<Value>(text) {
        Ok(value) if value.is_object() => Found::Settings(value),
        _ => match set_aside(path) {
            Ok(kept) => Found::SetAside(kept),
            Err(error) => Found::Unreadable(error.to_string()),
        },
    }
}

/// Renames a damaged file, never over an earlier one.
fn set_aside(path: &Path) -> io::Result<PathBuf> {
    for number in 1..1000 {
        let kept = path.with_file_name(format!("settings.damaged-{number}.json"));
        if !kept.try_exists()? {
            fs::rename(path, &kept)?;
            return Ok(kept);
        }
    }
    Err(io::Error::from(ErrorKind::AlreadyExists))
}

/// Writes through a temporary file, so a crash cannot leave half a file.
fn write(path: &Path, settings: &Value) -> io::Result<()> {
    let text = serde_json::to_string_pretty(settings).map_err(io::Error::other)?;
    if text.len() > LARGEST {
        return Err(io::Error::other("the settings are too large"));
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

#[derive(Default)]
struct Inner {
    loaded: bool,
    /// The file is read once; after that this is what is in it.
    settings: Option<Value>,
    read_only: Option<String>,
}

#[derive(Default)]
pub struct Store(Mutex<Inner>);

impl Store {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

fn path(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    Ok(folder.join(FILE))
}

/// Reads the file the first time. Returns a notice if something went wrong.
fn load_once(inner: &mut Inner, path: &Path) -> Option<(&'static str, String)> {
    if inner.loaded {
        return None;
    }
    inner.loaded = true;
    match read(path) {
        Found::Settings(value) => inner.settings = Some(value),
        Found::Nothing => {}
        Found::SetAside(kept) => {
            let name = kept.file_name().unwrap_or_default().to_string_lossy();
            return Some((
                "Settings reset to defaults",
                format!("The settings file was damaged. A copy is kept as {name}."),
            ));
        }
        Found::Unreadable(error) => {
            inner.read_only = Some(error.clone());
            return Some(("Could not read the settings", error));
        }
    }
    None
}

/// The stored settings, or `null` if there are none yet.
#[tauri::command]
pub async fn settings_load(app: AppHandle) -> Result<Option<Value>, String> {
    let path = path(&app)?;
    let (settings, notice) = {
        let store = app.state::<Store>();
        let mut inner = store.lock();
        let notice = load_once(&mut inner, &path);
        (inner.settings.clone(), notice)
    };
    if let Some((title, detail)) = notice {
        log_error!("{title}: {detail}");
        capture::notify(&app, title, &detail);
    }
    Ok(settings)
}

/// Stores new settings and tells every window.
#[tauri::command]
pub async fn settings_save(app: AppHandle, settings: Value) -> Result<(), String> {
    if !settings.is_object() {
        return Err("the settings must be an object".into());
    }
    let path = path(&app)?;
    {
        let store = app.state::<Store>();
        // Held while writing, so two saves can never run over each other.
        let mut inner = store.lock();
        load_once(&mut inner, &path);
        if let Some(reason) = &inner.read_only {
            return Err(format!(
                "the settings file could not be read, so it is left alone: {reason}"
            ));
        }
        write(&path, &settings).map_err(|error| error.to_string())?;
        inner.settings = Some(settings);
    }
    app.emit("settings-changed", ())
        .map_err(|error| error.to_string())
}

/// Says which stored values could not be used.
#[tauri::command]
pub async fn settings_report(app: AppHandle, problems: Vec<String>) {
    let mut named: Vec<String> = problems.iter().take(3).cloned().collect();
    if problems.len() > named.len() {
        named.push(format!("{} more", problems.len() - named.len()));
    }
    let detail = format!(
        "Check these in settings.json; safe values are in use: {}",
        named.join(", ")
    );
    log_error!("{detail}");
    capture::notify(&app, "Some settings could not be used", &detail);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ab-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn settings_survive_a_round_trip_and_a_missing_file_is_nothing() {
        let folder = folder("trip");
        let file = folder.join("deeper").join(FILE);
        assert!(matches!(read(&file), Found::Nothing));
        let settings = json!({ "theme": "dark", "name": "안녕" });
        write(&file, &settings).unwrap();
        write(&file, &settings).unwrap();
        assert!(matches!(read(&file), Found::Settings(found) if found == settings));
        // With a byte order mark, as some editors save it.
        fs::write(&file, "\u{feff}{\"theme\":\"light\"}").unwrap();
        assert!(matches!(read(&file), Found::Settings(found) if found["theme"] == "light"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_earlier_copies_survive() {
        let folder = folder("damaged");
        let file = folder.join(FILE);
        for (number, damaged) in [(1, "{ not json"), (2, "[1, 2]")] {
            fs::write(&file, damaged).unwrap();
            let Found::SetAside(kept) = read(&file) else {
                panic!("not set aside");
            };
            assert!(kept.ends_with(format!("settings.damaged-{number}.json")));
            assert!(!file.exists());
        }
        assert_eq!(
            fs::read_to_string(folder.join("settings.damaged-1.json")).unwrap(),
            "{ not json"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written_over() {
        let folder = folder("unreadable");
        // A folder where the file should be cannot be read as a file.
        let file = folder.join(FILE);
        fs::create_dir_all(&file).unwrap();
        let mut inner = Inner::default();
        assert!(load_once(&mut inner, &file).is_some());
        assert!(inner.read_only.is_some());
        assert!(load_once(&mut inner, &file).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}

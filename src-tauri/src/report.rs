//! What went wrong, kept in a small file in the app's data folder and, where the
//! user should know, said in a notice. Nothing is sent anywhere.
//!
//! The log must never hold what the user typed or copied. Everything written to
//! it is the app's own wording and the system's error text.

use std::any::Any;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, Manager};

use crate::capture;

pub const LOG: &str = "app.log";
/// The one earlier log that is kept.
const OLD_LOG: &str = "app.old.log";
/// Left behind by a crash, to be mentioned at the next start.
const CRASHED: &str = "crashed";
/// A log grows to about this, so the two together stay small.
const LOG_LIMIT: u64 = 128 * 1024;
const LONGEST_LINE: usize = 600;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
/// One line is written at a time.
static WRITING: Mutex<()> = Mutex::new(());

/// Records a problem: `log_error!("could not do it: {error}")`.
macro_rules! log_error {
    ($($part:tt)*) => {
        $crate::report::log(&format!($($part)*))
    };
}
pub(crate) use log_error;

/// A line fit for the log: on one line, and not endless.
fn tidy(message: &str) -> String {
    message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(LONGEST_LINE)
        .collect()
}

/// Appends a line, first setting a full log aside in place of the older one.
fn append(folder: &Path, line: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let path = folder.join(LOG);
    let size = fs::metadata(&path).map_or(0, |found| found.len());
    if size + line.len() as u64 > LOG_LIMIT {
        fs::rename(&path, folder.join(OLD_LOG))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

fn timestamp() -> String {
    let [year, month, day, hour, minute, second] = capture::local_time();
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// Writes to the log, and to the terminal while developing. Never fails: there
/// is nowhere left to report a log that cannot be written.
pub fn log(message: &str) {
    let message = tidy(message);
    eprintln!("{message}");
    if let Some(folder) = FOLDER.get() {
        let _writing = WRITING.lock().unwrap_or_else(|error| error.into_inner());
        let _ = append(folder, &format!("{}  {message}", timestamp()));
    }
}

/// What to record about a crash. A message put together while running may quote
/// the text being worked on, so only one written out in the code is kept.
fn describe_crash(location: Option<String>, payload: &(dyn Any + Send)) -> String {
    let place = location.unwrap_or_else(|| "an unknown place".into());
    match payload.downcast_ref::<&'static str>() {
        Some(message) => format!("crash at {place}: {message}"),
        None => format!("crash at {place}"),
    }
}

/// Makes crashes leave a trace. Call before anything else can fail.
pub fn watch_for_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(ToString::to_string);
        log(&describe_crash(location, info.payload()));
        if let Some(folder) = FOLDER.get() {
            let _ = fs::write(folder.join(CRASHED), []);
        }
        usual(info);
    }));
}

/// Where to write. Until this is called, problems only reach the terminal.
pub fn init(app: &AppHandle) {
    match app.path().app_data_dir() {
        Ok(folder) => {
            let _ = FOLDER.set(folder);
        }
        Err(error) => eprintln!("there is no folder for the log: {error}"),
    }
}

/// Whether the last run crashed. Answers yes only once.
fn take_crash(folder: &Path) -> bool {
    fs::remove_file(folder.join(CRASHED)).is_ok()
}

/// Mentions a crash of the last run, once, when the app is ready to.
#[tauri::command]
pub async fn report_last_crash(app: AppHandle) {
    if FOLDER.get().is_some_and(|folder| take_crash(folder)) {
        capture::notify(
            &app,
            "Assistive Button closed unexpectedly",
            r"It is running again. Details are in app.log, in %APPDATA%\com.assistivebutton.app",
        );
    }
}

/// Something the user asked for did not work: it is logged, and they are told.
/// `what` names it, such as an action's label.
#[tauri::command]
pub async fn report_problem(app: AppHandle, what: String, error: String) {
    log_error!("{what} failed: {error}");
    capture::notify(&app, &format!("{what} didn't work"), &tidy(&error));
}

/// A problem in a page that needs no notice.
#[tauri::command]
pub fn log_problem(message: String) {
    log(&message);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ab-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_line_stays_one_line_of_bounded_length() {
        assert_eq!(tidy("a\r\nb\tc"), "a  b c");
        assert_eq!(tidy(&"x".repeat(5000)).len(), LONGEST_LINE);
        assert_eq!(tidy(&"안".repeat(5000)).chars().count(), LONGEST_LINE);
    }

    #[test]
    fn a_full_log_is_set_aside_and_only_one_old_one_is_kept() {
        let folder = folder("rotate");
        let line = "y".repeat(1000);
        // Enough to fill the log twice over.
        for _ in 0..300 {
            append(&folder, &line).unwrap();
        }
        let size = |name: &str| fs::metadata(folder.join(name)).unwrap().len();
        assert!(size(LOG) <= LOG_LIMIT + 1);
        assert!(size(OLD_LOG) <= LOG_LIMIT + 1);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_crash_message_made_while_running_is_left_out() {
        let at = Some("src/note.rs:1:2".to_owned());
        let fixed: Box<dyn Any + Send> = Box::new("the lock was poisoned");
        assert_eq!(
            describe_crash(at.clone(), fixed.as_ref()),
            "crash at src/note.rs:1:2: the lock was poisoned"
        );
        let quoting: Box<dyn Any + Send> =
            Box::new(String::from("byte 3 is inside a character of `my secret`"));
        assert_eq!(
            describe_crash(at, quoting.as_ref()),
            "crash at src/note.rs:1:2"
        );
        assert_eq!(
            describe_crash(None, quoting.as_ref()),
            "crash at an unknown place"
        );
    }

    #[test]
    fn a_crash_is_mentioned_only_once() {
        let folder = folder("crash");
        fs::create_dir_all(&folder).unwrap();
        assert!(!take_crash(&folder));
        fs::write(folder.join(CRASHED), []).unwrap();
        assert!(take_crash(&folder));
        assert!(!take_crash(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}

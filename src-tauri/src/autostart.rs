//! Starting the app when the user signs in, through the `Run` key of their own
//! account. It needs no administrator rights and affects no one else.
//!
//! Task Manager (and Settings > Apps > Startup) can turn an entry off without
//! removing it. That choice is respected: only the user ticking the box in the
//! app's own settings turns it back on.

use serde::Serialize;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Windows records which entries the user has turned off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Must stay the product name: the uninstaller removes the entry of that name.
const NAME: &str = "Assistive Button";

/// Which registry values hold the entry. Tests use keys of their own.
struct Places<'a> {
    run: &'a str,
    approved: &'a str,
    name: &'a str,
}

const REAL: Places = Places {
    run: RUN,
    approved: APPROVED,
    name: NAME,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Status {
    /// False in a development build, which cannot start without its server.
    available: bool,
    /// There is a startup entry.
    registered: bool,
    /// Windows has been told not to run it.
    blocked: bool,
}

/// The command to run. Quoted, so that a space in the path can neither break it
/// nor make Windows run a different program.
fn command_line(program: &str) -> String {
    format!("\"{program}\"")
}

/// Windows marks an entry that is turned off with an odd first byte.
fn is_off(record: &[u8]) -> bool {
    record.first().is_some_and(|first| first & 1 == 1)
}

fn status(places: &Places) -> Result<Status, String> {
    Ok(Status {
        available: true,
        registered: registry::read_text(places.run, places.name)?.is_some(),
        blocked: registry::read_bytes(places.approved, places.name)?
            .is_some_and(|record| is_off(&record)),
    })
}

/// Makes the entry match `wanted`. `explicit` means the user just asked for it,
/// which also undoes having turned it off in Windows.
fn apply(places: &Places, command: &str, wanted: bool, explicit: bool) -> Result<Status, String> {
    let entry = registry::read_text(places.run, places.name)?;
    if !wanted {
        if entry.is_some() {
            registry::delete(places.run, places.name)?;
        }
    } else {
        // Rewritten only when it differs, such as after the app has moved. This
        // never changes whether Windows has it turned off.
        if entry.as_deref() != Some(command) {
            registry::write_text(places.run, places.name, command)?;
        }
        if explicit && status(places)?.blocked {
            // With no record, Windows runs the entry.
            registry::delete(places.approved, places.name)?;
        }
    }
    status(places)
}

/// A development build never touches the startup entry, in either direction.
const AVAILABLE: bool = !cfg!(debug_assertions);

#[tauri::command]
pub fn autostart_status() -> Result<Status, String> {
    if !AVAILABLE {
        return Ok(Status::default());
    }
    status(&REAL)
}

#[tauri::command]
pub fn autostart_apply(enabled: bool, explicit: bool) -> Result<Status, String> {
    if !AVAILABLE {
        return Ok(Status::default());
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let program = program
        .to_str()
        .ok_or("the app's path cannot be written to the registry")?;
    apply(&REAL, &command_line(program), enabled, explicit)
}

/// Values under keys of the current user.
#[cfg(windows)]
mod registry {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::HSTRING;

    fn check(status: WIN32_ERROR) -> Result<(), String> {
        status.ok().map_err(|error| error.to_string())
    }

    /// The raw value, or `None` if it or its key is not there.
    fn read(key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Result<Option<Vec<u8>>, String> {
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        let mut size = 0u32;
        // SAFETY: with no buffer this only reports the size, into a live u32.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                kind,
                None,
                None,
                Some(&mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        let mut data = vec![0u8; size as usize];
        // SAFETY: `size` is the length of the live buffer `data`.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &key,
                &name,
                kind,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        check(status)?;
        data.truncate(size as usize);
        Ok(Some(data))
    }

    pub fn read_text(key: &str, name: &str) -> Result<Option<String>, String> {
        Ok(read(key, name, RRF_RT_REG_SZ)?.map(|bytes| {
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&pair| u16::from_le_bytes(pair))
                .take_while(|&unit| unit != 0)
                .collect();
            String::from_utf16_lossy(&units)
        }))
    }

    pub fn read_bytes(key: &str, name: &str) -> Result<Option<Vec<u8>>, String> {
        read(key, name, RRF_RT_REG_BINARY)
    }

    /// Writes text, creating the key if needed.
    pub fn write_text(key: &str, name: &str, text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: `wide` is null-terminated and its length in bytes is given.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                &HSTRING::from(name),
                REG_SZ.0,
                Some(wide.as_ptr().cast()),
                (wide.len() * 2) as u32,
            )
        };
        check(status)
    }

    pub fn delete(key: &str, name: &str) -> Result<(), String> {
        // SAFETY: both names are live, terminated strings.
        let status = unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name))
        };
        match status {
            ERROR_FILE_NOT_FOUND => Ok(()),
            other => check(other),
        }
    }
}

#[cfg(not(windows))]
mod registry {
    const UNSUPPORTED: &str = "only supported on Windows";

    pub fn read_text(_key: &str, _name: &str) -> Result<Option<String>, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn read_bytes(_key: &str, _name: &str) -> Result<Option<Vec<u8>>, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn write_text(_key: &str, _name: &str, _text: &str) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn delete(_key: &str, _name: &str) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_BINARY, RegDeleteTreeW, RegSetKeyValueW,
    };
    use windows::core::HSTRING;

    /// Keys of one test's own, removed afterwards even if it fails.
    struct Sandbox {
        root: String,
        run: String,
        approved: String,
    }

    impl Sandbox {
        fn new(test: &str) -> Self {
            let root = format!(
                r"Software\AssistiveButtonTest-{test}-{}",
                std::process::id()
            );
            Self {
                run: format!(r"{root}\Run"),
                approved: format!(r"{root}\Approved"),
                root,
            }
        }

        fn places(&self) -> Places<'_> {
            Places {
                run: &self.run,
                approved: &self.approved,
                name: NAME,
            }
        }

        fn entry(&self) -> Option<String> {
            registry::read_text(&self.run, NAME).unwrap()
        }

        /// What Task Manager writes when the user turns an entry off or on.
        fn task_manager(&self, off: bool) {
            let mut record = [0u8; 12];
            record[0] = if off { 3 } else { 2 };
            // SAFETY: writes a live buffer of the stated length to a test key.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &HSTRING::from(&self.approved),
                    &HSTRING::from(NAME),
                    REG_BINARY.0,
                    Some(record.as_ptr().cast()),
                    record.len() as u32,
                )
                .ok()
                .unwrap();
            }
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            // SAFETY: removes only this test's own key.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&self.root)) };
        }
    }

    #[test]
    fn the_entry_has_the_name_the_uninstaller_removes() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["productName"], NAME);
    }

    #[test]
    fn the_command_is_quoted() {
        assert_eq!(
            command_line(r"C:\Program Files\Assistive Button\app.exe"),
            r#""C:\Program Files\Assistive Button\app.exe""#
        );
    }

    #[test]
    fn the_entry_is_added_followed_and_removed() {
        let sandbox = Sandbox::new("entry");
        let places = sandbox.places();
        assert!(!status(&places).unwrap().registered);
        // Removing what is not there is not an error.
        apply(&places, "\"old\"", false, false).unwrap();
        let added = apply(&places, "\"C:\\한 글\\app.exe\"", true, false).unwrap();
        assert!(added.registered && !added.blocked);
        assert_eq!(sandbox.entry().unwrap(), "\"C:\\한 글\\app.exe\"");
        // The app has moved.
        apply(&places, "\"moved\"", true, false).unwrap();
        assert_eq!(sandbox.entry().unwrap(), "\"moved\"");
        let removed = apply(&places, "\"moved\"", false, true).unwrap();
        assert!(!removed.registered);
        assert_eq!(sandbox.entry(), None);
    }

    #[test]
    fn turning_it_off_in_windows_is_respected_until_asked_for_again() {
        let sandbox = Sandbox::new("blocked");
        let places = sandbox.places();
        apply(&places, "\"app\"", true, false).unwrap();
        sandbox.task_manager(true);
        // As at every start: it stays off, even when the path changes.
        for command in ["\"app\"", "\"moved\""] {
            assert!(apply(&places, command, true, false).unwrap().blocked);
        }
        // The user ticks the box.
        let asked = apply(&places, "\"moved\"", true, true).unwrap();
        assert!(asked.registered && !asked.blocked);
        sandbox.task_manager(false);
        assert!(!status(&places).unwrap().blocked);
    }
}

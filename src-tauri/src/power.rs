//! System switches and commands behind the System actions: keep awake, lock,
//! show desktop and dark mode. None of them needs administrator rights.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::AppHandle;

use crate::report::log_error;

static AWAKE: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn keep_awake_get() -> bool {
    AWAKE.load(Ordering::Relaxed)
}

/// Keeps the computer and screen on until switched off or the app quits.
#[tauri::command]
pub fn keep_awake_set(app: AppHandle, awake: bool) -> Result<(), String> {
    // The request belongs to the thread that makes it and ends with it, so it is
    // always made on the main thread, which lasts as long as the app.
    app.run_on_main_thread(move || match windows_calls::keep_awake(awake) {
        Ok(()) => AWAKE.store(awake, Ordering::Relaxed),
        Err(error) => log_error!("could not change keep awake: {error}"),
    })
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn lock_screen() -> Result<(), String> {
    windows_calls::lock().map_err(|error| error.to_string())
}

/// Shows the desktop, or brings the windows back, like `Win+D`.
#[tauri::command]
pub async fn show_desktop() -> Result<(), String> {
    windows_calls::toggle_desktop().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn dark_mode_get() -> Result<bool, String> {
    windows_calls::apps_use_dark().map_err(|error| error.to_string())
}

/// Switches Windows and apps between dark and light. Runs off the UI thread, as
/// telling every window about the change can take a moment.
#[tauri::command]
pub async fn dark_mode_set(dark: bool) -> Result<(), String> {
    windows_calls::set_dark(dark).map_err(|error| error.to_string())
}

#[cfg(windows)]
mod windows_calls {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
    };
    use windows::Win32::System::Shutdown::LockWorkStation;
    use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use windows::core::{Error, PCWSTR, Result, w};

    const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    /// Windows keeps apps' theme and the taskbar's separately.
    const APPS: PCWSTR = w!("AppsUseLightTheme");
    const SYSTEM: PCWSTR = w!("SystemUsesLightTheme");

    pub fn keep_awake(awake: bool) -> Result<()> {
        let state = if awake {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        // SAFETY: takes flags only. Zero means the request was refused.
        match unsafe { SetThreadExecutionState(state) }.0 {
            0 => Err(Error::from_thread()),
            _ => Ok(()),
        }
    }

    pub fn lock() -> Result<()> {
        // SAFETY: takes no arguments.
        unsafe { LockWorkStation() }
    }

    pub fn toggle_desktop() -> Result<()> {
        // SAFETY: COM is initialised for this call and balanced afterwards; the
        // shell object is released before that.
        unsafe {
            let initialised = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let result = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL)
                .and_then(|shell| shell.ToggleDesktop());
            if initialised {
                CoUninitialize();
            }
            result
        }
    }

    pub fn apps_use_dark() -> Result<bool> {
        let mut light = 1u32;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: the buffer and its size describe one live u32.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PERSONALIZE,
                APPS,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut light).cast()),
                Some(&mut size),
            )
        };
        status.ok()?;
        Ok(light == 0)
    }

    pub fn set_dark(dark: bool) -> Result<()> {
        let light = u32::from(!dark);
        for name in [APPS, SYSTEM] {
            // SAFETY: writes one live u32 under the current user's own key.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    PERSONALIZE,
                    name,
                    REG_DWORD.0,
                    Some((&raw const light).cast()),
                    size_of::<u32>() as u32,
                )
                .ok()?;
            }
        }
        // Tells running windows to re-read the theme.
        let area = w!("ImmersiveColorSet");
        // SAFETY: `area` is a static, null-terminated string. Hung windows are
        // skipped rather than waited for.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(area.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                200,
                None,
            );
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod windows_calls {
    type Result<T> = std::result::Result<T, &'static str>;
    const UNSUPPORTED: &str = "only supported on Windows";

    pub fn keep_awake(_awake: bool) -> Result<()> {
        Err(UNSUPPORTED)
    }
    pub fn lock() -> Result<()> {
        Err(UNSUPPORTED)
    }
    pub fn toggle_desktop() -> Result<()> {
        Err(UNSUPPORTED)
    }
    pub fn apps_use_dark() -> Result<bool> {
        Err(UNSUPPORTED)
    }
    pub fn set_dark(_dark: bool) -> Result<()> {
        Err(UNSUPPORTED)
    }
}

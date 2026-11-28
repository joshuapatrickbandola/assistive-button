//! The brightness of a built-in screen, through Windows Management
//! Instrumentation (WMI). External monitors do not offer this, and the slider is
//! then hidden.

/// Not all the way to zero, so the slider cannot leave the screen unreadable.
const DIMMEST: u8 = 5;

fn clamp(percent: u8) -> u8 {
    percent.clamp(DIMMEST, 100)
}

/// The current brightness in percent, or `None` if no screen supports it.
#[tauri::command]
pub async fn brightness_get() -> Option<u8> {
    on_com_thread(wmi::get).ok().flatten()
}

#[tauri::command]
pub async fn brightness_set(percent: u8) -> Result<(), String> {
    on_com_thread(move || wmi::set(clamp(percent)))
}

/// WMI calls block, and COM is set up and torn down around each of them.
fn on_com_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(work)
        .join()
        .map_err(|_| "the brightness request failed".to_owned())?
}

#[cfg(windows)]
mod wmi {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoSetProxyBlanket, CoUninitialize, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE, WbemLocator,
    };
    use windows::core::{BSTR, PCWSTR, Result, w};

    /// Runs `work` against the namespace the monitor classes live in.
    fn with_services<T>(work: impl FnOnce(&IWbemServices) -> Result<T>) -> Result<T> {
        // SAFETY: COM is initialised here and balanced below, after every
        // interface created in between has been dropped.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let result = connect().and_then(|services| work(&services));
            CoUninitialize();
            result
        }
    }

    /// SAFETY: COM must be initialised on this thread.
    unsafe fn connect() -> Result<IWbemServices> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let empty = BSTR::new();
            let services = locator.ConnectServer(
                &BSTR::from(r"ROOT\WMI"),
                &empty,
                &empty,
                &empty,
                0,
                &empty,
                None,
            )?;
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )?;
            Ok(services)
        }
    }

    /// The first instance of `class` that belongs to an active screen.
    fn first_active(services: &IWbemServices, class: &str) -> Result<Option<IWbemClassObject>> {
        let query = format!("SELECT * FROM {class} WHERE Active = TRUE");
        // SAFETY: valid strings, and a one-element buffer for one result.
        unsafe {
            let rows = services.ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(query),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )?;
            let mut row = [None];
            let mut returned = 0;
            rows.Next(WBEM_INFINITE, &mut row, &mut returned).ok()?;
            Ok(row[0].take())
        }
    }

    fn property(object: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> {
        let mut value = VARIANT::default();
        // SAFETY: `name` is a static string and `value` a live variant.
        unsafe { object.Get(name, 0, &mut value, None, None)? };
        Ok(value)
    }

    /// `None` for a screen without brightness control, which WMI reports either
    /// as an error or as no instances.
    pub fn get() -> std::result::Result<Option<u8>, String> {
        with_services(|services| {
            let Some(screen) = first_active(services, "WmiMonitorBrightness")? else {
                return Ok(None);
            };
            let value = property(&screen, w!("CurrentBrightness"))?;
            Ok(Some(u32::try_from(&value)?.min(100) as u8))
        })
        .map_err(|error| error.to_string())
    }

    pub fn set(percent: u8) -> std::result::Result<(), String> {
        const CLASS: &str = "WmiMonitorBrightnessMethods";
        with_services(|services| {
            let Some(screen) = first_active(services, CLASS)? else {
                return Ok(false);
            };
            let path = BSTR::try_from(&property(&screen, w!("__PATH"))?)?;
            // SAFETY: valid names and live interfaces throughout; the argument
            // object is built from the method's own signature.
            unsafe {
                let mut class = None;
                services.GetObject(
                    &BSTR::from(CLASS),
                    Default::default(),
                    None,
                    Some(&mut class),
                    None,
                )?;
                let Some(class) = class else {
                    return Ok(false);
                };
                let mut signature = None;
                class.GetMethod(
                    w!("WmiSetBrightness"),
                    0,
                    &mut signature,
                    std::ptr::null_mut(),
                )?;
                let Some(signature) = signature else {
                    return Ok(false);
                };
                let arguments = signature.SpawnInstance(0)?;
                // Seconds to take over the change; WMI wants a 32-bit integer.
                arguments.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
                arguments.Put(w!("Brightness"), 0, &VARIANT::from(percent), 0)?;
                services.ExecMethod(
                    &path,
                    &BSTR::from("WmiSetBrightness"),
                    Default::default(),
                    None,
                    &arguments,
                    None,
                    None,
                )?;
            }
            Ok(true)
        })
        .map_err(|error| error.to_string())
        .and_then(|supported| {
            if supported {
                Ok(())
            } else {
                Err("this screen does not support brightness control".into())
            }
        })
    }
}

#[cfg(not(windows))]
mod wmi {
    pub fn get() -> Result<Option<u8>, String> {
        Ok(None)
    }
    pub fn set(_percent: u8) -> Result<(), String> {
        Err("only supported on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_never_goes_fully_dark_or_past_full() {
        assert_eq!(clamp(0), DIMMEST);
        assert_eq!(clamp(40), 40);
        assert_eq!(clamp(250), 100);
    }
}

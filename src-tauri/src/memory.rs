//! Asks the button's web view to use less memory while the button is hidden,
//! which is nearly all the time.

use tauri::WebviewWindow;

use crate::report::log_error;

/// `low` while there is nothing to draw. Call on the UI thread, and go back to
/// normal before showing anything.
#[cfg(windows)]
pub fn set_low(window: &WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows_core::Interface;

    let asked = window.with_webview(move |webview| {
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: runs on the web view's own thread, on a live controller.
        let result = unsafe {
            webview
                .controller()
                .CoreWebView2()
                // Older versions of the web view have no such setting.
                .and_then(|core| core.cast::<ICoreWebView2_19>())
                .and_then(|core| core.SetMemoryUsageTargetLevel(level))
        };
        if let Err(error) = result {
            log_error!("could not change the web view's memory use: {error}");
        }
    });
    if let Err(error) = asked {
        log_error!("could not reach the web view: {error}");
    }
}

#[cfg(not(windows))]
pub fn set_low(_window: &WebviewWindow, _low: bool) {}

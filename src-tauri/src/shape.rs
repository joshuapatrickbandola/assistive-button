//! Which parts of the overlay window receive the mouse. Anything outside is not
//! part of the window at all, so clicks there reach whatever is behind it.

use tauri::WebviewWindow;

use crate::controller::Interaction;

#[cfg(windows)]
pub fn apply(window: &WebviewWindow, interaction: Interaction) -> tauri::Result<()> {
    use windows::Win32::Graphics::Gdi::{CreateEllipticRgn, DeleteObject, SetWindowRgn};

    window.set_ignore_cursor_events(interaction == Interaction::PassThrough)?;
    let hwnd = window.hwnd()?;
    // SAFETY: `hwnd` belongs to a live window. The system takes ownership of the
    // region when `SetWindowRgn` succeeds, so it is only deleted on failure.
    // No region means the whole window.
    unsafe {
        let region = match interaction {
            Interaction::Ellipse { center, radius } => Some(CreateEllipticRgn(
                center.0 - radius.0,
                center.1 - radius.1,
                center.0 + radius.0 + 1,
                center.1 + radius.1 + 1,
            )),
            Interaction::PassThrough | Interaction::Capture => None,
        };
        if SetWindowRgn(hwnd, region, true) == 0
            && let Some(region) = region
        {
            let _ = DeleteObject(region.into());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply(window: &WebviewWindow, interaction: Interaction) -> tauri::Result<()> {
    window.set_ignore_cursor_events(interaction == Interaction::PassThrough)
}

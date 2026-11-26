//! Which parts of the overlay window receive the mouse. Anything outside is not
//! part of the window at all, so clicks there reach whatever is behind it.

use tauri::WebviewWindow;

use crate::controller::{Interaction, Part};

#[cfg(windows)]
pub fn apply(window: &WebviewWindow, interaction: Interaction) -> tauri::Result<()> {
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateEllipticRgn, CreateRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
    };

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
            Interaction::Parts(parts) => {
                let all = CreateRectRgn(0, 0, 0, 0);
                for Part { rect, round } in parts {
                    let (right, bottom) = (rect.x + rect.width, rect.y + rect.height);
                    let piece = if round {
                        CreateEllipticRgn(rect.x, rect.y, right + 1, bottom + 1)
                    } else {
                        CreateRectRgn(rect.x, rect.y, right, bottom)
                    };
                    CombineRgn(Some(all), Some(all), Some(piece), RGN_OR);
                    let _ = DeleteObject(piece.into());
                }
                Some(all)
            }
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

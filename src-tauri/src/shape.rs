//! Window shape. Clipping the square window to an ellipse means the corners are
//! not part of the window at all, so clicks there reach whatever is behind it.

use tauri::WebviewWindow;

use crate::geometry::{self, Rect};

/// Clips the window to the circle that fills its current size. With `within`,
/// anything outside that screen area is cut off too.
#[cfg(windows)]
pub fn apply(window: &WebviewWindow, within: Option<Rect>) -> tauri::Result<()> {
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateEllipticRgn, CreateRectRgn, DeleteObject, RGN_AND, SetWindowRgn,
    };

    let size = window.outer_size()?;
    let hwnd = window.hwnd()?;
    let visible = match within {
        Some(area) => {
            let position = window.outer_position()?;
            let bounds = Rect {
                x: position.x,
                y: position.y,
                width: size.width as i32,
                height: size.height as i32,
            };
            Some(geometry::visible_part(bounds, area))
        }
        None => None,
    };
    // SAFETY: `hwnd` belongs to a live window. The system takes ownership of the
    // region when `SetWindowRgn` succeeds, so it is only deleted on failure.
    unsafe {
        let region = CreateEllipticRgn(0, 0, size.width as i32 + 1, size.height as i32 + 1);
        if let Some(part) = visible {
            let clip = CreateRectRgn(part.x, part.y, part.x + part.width, part.y + part.height);
            CombineRgn(Some(region), Some(region), Some(clip), RGN_AND);
            let _ = DeleteObject(clip.into());
        }
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply(_window: &WebviewWindow, _within: Option<Rect>) -> tauri::Result<()> {
    Ok(())
}

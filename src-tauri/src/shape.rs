//! Window shape. Clipping the square window to an ellipse means the corners are
//! not part of the window at all, so clicks there reach whatever is behind it.

use tauri::WebviewWindow;

/// Clips the window to the circle that fills its current size.
#[cfg(windows)]
pub fn apply_circle(window: &WebviewWindow) -> tauri::Result<()> {
    use windows::Win32::Graphics::Gdi::{CreateEllipticRgn, DeleteObject, SetWindowRgn};

    let size = window.outer_size()?;
    let hwnd = window.hwnd()?;
    // SAFETY: `hwnd` belongs to a live window. The system takes ownership of the
    // region when `SetWindowRgn` succeeds, so it is only deleted on failure.
    unsafe {
        let region = CreateEllipticRgn(0, 0, size.width as i32 + 1, size.height as i32 + 1);
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply_circle(_window: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

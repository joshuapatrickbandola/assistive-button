//! Keeps the overlay window free of any frame Windows could draw.
//!
//! The window library gives every window a title bar's styles, even one without
//! decorations, and only hides the bar. The overlay has a custom shape, and for
//! such a window Windows sometimes paints that bar itself, in an old style: a
//! pale frame with a close button flashed around the button while it was
//! clicked or dragged. A window without the styles has nothing to paint.
//!
//! Even then a pale strip could appear where the bar had been, as a click closed
//! the menu and the window gave up the keyboard. So the window's handling of the
//! frame's paint messages is turned off too, in [`crate::hook`].

use windows::Win32::UI::WindowsAndMessaging::{
    WINDOW_EX_STYLE, WINDOW_STYLE, WS_CAPTION, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

/// The styles without a title bar, buttons or border. `WS_POPUP` stops Windows
/// giving a title bar back, as it does to ordinary windows.
pub fn style(wanted: u32) -> u32 {
    let frame: WINDOW_STYLE =
        WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
    (wanted & !frame.0) | WS_POPUP.0
}

/// The extended styles without a raised edge.
pub fn extended_style(wanted: u32) -> u32 {
    let edge: WINDOW_EX_STYLE = WS_EX_WINDOWEDGE;
    wanted & !edge.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_VISIBLE,
    };

    #[test]
    fn nothing_that_draws_a_frame_is_left() {
        // What the window library asks for on an undecorated, resizable window.
        let asked = WS_CAPTION
            | WS_CLIPSIBLINGS
            | WS_SYSMENU
            | WS_THICKFRAME
            | WS_MINIMIZEBOX
            | WS_MAXIMIZEBOX
            | WS_VISIBLE;
        assert_eq!(style(asked.0), (WS_POPUP | WS_CLIPSIBLINGS | WS_VISIBLE).0);
        // Asking again changes nothing more.
        assert_eq!(style(style(asked.0)), style(asked.0));
    }

    #[test]
    fn what_decides_clicks_and_focus_is_kept() {
        let kept = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        assert_eq!(extended_style((kept | WS_EX_WINDOWEDGE).0), kept.0);
    }
}

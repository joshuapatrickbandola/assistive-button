//! The Windows side: being told about copies, and honouring the marks that apps
//! such as password managers put on things that must not be remembered.

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::{PCWSTR, w};

use super::Marks;

/// Asks for `WM_CLIPBOARDUPDATE` to be sent to `window`, or stops asking.
pub fn listen(window: HWND, on: bool) -> windows::core::Result<()> {
    // SAFETY: the window is one of the app's own, alive for as long as it runs.
    unsafe {
        if on {
            AddClipboardFormatListener(window)
        } else {
            RemoveClipboardFormatListener(window)
        }
    }
}

/// Changes with every change to the clipboard.
pub fn sequence() -> u32 {
    // SAFETY: takes no arguments and only reads a counter.
    unsafe { GetClipboardSequenceNumber() }
}

fn format(name: PCWSTR) -> u32 {
    // SAFETY: `name` is a constant, terminated string.
    unsafe { RegisterClipboardFormatW(name) }
}

fn is_present(format: u32) -> bool {
    // SAFETY: only asks whether the format is there.
    format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// The marks on what is on the clipboard now. `None` if they could not be read,
/// for instance because another app has the clipboard open.
pub fn marks() -> Option<Marks> {
    let can_include = format(w!("CanIncludeInClipboardHistory"));
    Some(Marks {
        hidden_from_monitors: is_present(format(w!(
            "ExcludeClipboardContentFromMonitorProcessing"
        ))),
        // An older convention that some password managers still use.
        ignore_viewers: is_present(format(w!("Clipboard Viewer Ignore"))),
        can_include: match is_present(can_include) {
            true => Some(read_number(can_include)?),
            false => None,
        },
    })
}

/// The number stored under a format. `None` if it cannot be read.
fn read_number(format: u32) -> Option<u32> {
    // SAFETY: the clipboard is closed again on every path. Its data is only read
    // while it is open and locked, after checking that it is large enough.
    unsafe {
        OpenClipboard(None).ok()?;
        let number = GetClipboardData(format).ok().and_then(|handle| {
            let memory = HGLOBAL(handle.0);
            if GlobalSize(memory) < size_of::<u32>() {
                return None;
            }
            let data = GlobalLock(memory);
            if data.is_null() {
                return None;
            }
            let number = data.cast::<u32>().read_unaligned();
            let _ = GlobalUnlock(memory);
            Some(number)
        });
        let _ = CloseClipboard();
        number
    }
}

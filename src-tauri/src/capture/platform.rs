//! The few other things a capture needs from Windows.

use tauri::WebviewWindow;

use crate::edge::{Point, Rect};
use crate::report::log_error;

/// Leaves a window out of every screen capture while `hidden`. It stays visible
/// on the screen itself.
#[cfg(windows)]
pub fn exclude_from_capture(window: &WebviewWindow, hidden: bool) -> tauri::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let hwnd = window.hwnd()?;
    let affinity = if hidden {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    // SAFETY: `hwnd` is a live window owned by this process.
    if let Err(error) = unsafe { SetWindowDisplayAffinity(hwnd, affinity) } {
        log_error!("could not change what captures see: {error}");
    }
    Ok(())
}

/// The monitor containing `point`: its handle and bounds in physical pixels.
#[cfg(windows)]
pub fn monitor_at(point: Point) -> Option<(isize, Rect)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain queries; `info` is a live local of the declared size.
    let monitor = unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: point.0,
                y: point.1,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        monitor
    };
    let area = info.rcMonitor;
    let bounds = Rect {
        x: area.left,
        y: area.top,
        width: area.right - area.left,
        height: area.bottom - area.top,
    };
    Some((monitor.0 as isize, bounds))
}

/// Year, month, day, hour, minute and second, in local time.
#[cfg(windows)]
pub fn local_time() -> [u16; 6] {
    // SAFETY: takes no arguments and returns a value.
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    [
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
    ]
}

/// The performance counter in 100ns units, the clock WASAPI stamps audio with.
#[cfg(windows)]
pub fn performance_ticks() -> i64 {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut count, mut frequency) = (0i64, 0i64);
    // SAFETY: both write to live locals, and cannot fail on supported Windows.
    unsafe {
        let _ = QueryPerformanceCounter(&mut count);
        let _ = QueryPerformanceFrequency(&mut frequency);
    }
    (i128::from(count) * 10_000_000 / i128::from(frequency.max(1))) as i64
}

/// Selects the file in a new Explorer window.
#[cfg(windows)]
pub fn show_in_folder(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    // Explorer needs this exact quoting, which normal argument passing breaks.
    // Windows paths cannot contain quotes.
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(drop)
}

/// Opens the file in its default app.
#[cfg(windows)]
pub fn open_file(path: &std::path::Path) -> std::io::Result<()> {
    // Explorer opens a file path with its default app, with no shell parsing.
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(drop)
}

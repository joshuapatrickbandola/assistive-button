//! The tray icon and its menu: the way to hide and pause the button, open the
//! settings and quit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::report::log_error;
use crate::stage::{Stage, Status};
use crate::{capture, note, preferences};

const PAUSE: Duration = Duration::from_secs(60 * 60);
/// The longest Quit waits for a recording to be written out.
const SAVE_TIMEOUT: Duration = Duration::from_secs(20);
const ICON_SIDE: u32 = 32;

const VISIBILITY: &str = "visibility";
const PAUSING: &str = "pause";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// What the menu says for a given state of the button.
#[derive(Debug, PartialEq)]
struct Labels {
    visibility: &'static str,
    visibility_enabled: bool,
    pause: &'static str,
    pause_enabled: bool,
    tooltip: &'static str,
}

fn labels(status: Status) -> Labels {
    Labels {
        visibility: if status.shown {
            "Hide button"
        } else {
            "Show button"
        },
        // A recording must stay in sight, and a pause has to be ended first.
        visibility_enabled: !status.recording && !status.paused,
        pause: if status.paused {
            "Resume"
        } else {
            "Pause for 1 hour"
        },
        pause_enabled: !status.recording,
        tooltip: match (status.recording, status.paused) {
            (true, _) => "Assistive Button: recording",
            (false, true) => "Assistive Button: paused",
            (false, false) => "Assistive Button",
        },
    }
}

/// A black circle like the button, with a light rim so that it also shows on a
/// dark taskbar. Straight RGBA, top row first.
fn icon_pixels(side: u32) -> Vec<u8> {
    let middle = f64::from(side) / 2.0;
    let outer = middle - 1.0;
    let inner = outer - f64::from(side) / 12.0;
    // How much of a pixel at `distance` lies within `radius`.
    let covered = |radius: f64, distance: f64| (radius - distance + 0.5).clamp(0.0, 1.0);
    (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let distance = (f64::from(x) + 0.5 - middle).hypot(f64::from(y) + 0.5 - middle);
            let alpha = covered(outer, distance);
            let rim = if alpha > 0.0 {
                1.0 - covered(inner, distance)
            } else {
                0.0
            };
            let shade = (235.0 * rim).round() as u8;
            [shade, shade, shade, (255.0 * alpha).round() as u8]
        })
        .collect()
}

pub struct Tray {
    visibility: MenuItem<Wry>,
    pause: MenuItem<Wry>,
    /// What the menu was last told.
    status: Mutex<Status>,
}

impl Tray {
    fn status(&self) -> MutexGuard<'_, Status> {
        self.status
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

/// Adds the icon. [`update`] keeps its menu in step with the button.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let first = labels(Status::default());
    let visibility = MenuItem::with_id(
        app,
        VISIBILITY,
        first.visibility,
        first.visibility_enabled,
        None::<&str>,
    )?;
    let pause = MenuItem::with_id(app, PAUSING, first.pause, first.pause_enabled, None::<&str>)?;
    let settings = MenuItem::with_id(app, SETTINGS, "Settings", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &visibility,
            &pause,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )?;
    app.manage(Tray {
        visibility,
        pause,
        status: Mutex::default(),
    });
    TrayIconBuilder::with_id("main")
        .icon(Image::new_owned(
            icon_pixels(ICON_SIDE),
            ICON_SIDE,
            ICON_SIDE,
        ))
        .tooltip(first.tooltip)
        .menu(&menu)
        .on_menu_event(|app, event| chosen(app, event.id().as_ref()))
        .build(app)?;
    Ok(())
}

/// Brings the menu up to date. May be called from any thread.
pub fn update(app: &AppHandle, status: Status) {
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    *tray.status() = status;
    let labels = labels(status);
    let result = tray
        .visibility
        .set_text(labels.visibility)
        .and_then(|()| tray.visibility.set_enabled(labels.visibility_enabled))
        .and_then(|()| tray.pause.set_text(labels.pause))
        .and_then(|()| tray.pause.set_enabled(labels.pause_enabled))
        .and_then(|()| match app.tray_by_id("main") {
            Some(icon) => icon.set_tooltip(Some(labels.tooltip)),
            None => Ok(()),
        });
    if let Err(error) = result {
        log_error!("could not update the tray: {error}");
    }
}

fn chosen(app: &AppHandle, id: &str) {
    let status = *app.state::<Tray>().status();
    let stage = app.state::<Stage>();
    match id {
        VISIBILITY if status.shown => stage.hide(),
        VISIBILITY => stage.show(),
        PAUSING if status.paused => stage.resume(),
        PAUSING => stage.pause(PAUSE),
        SETTINGS => preferences::open(app),
        QUIT => quit(app),
        _ => {}
    }
}

/// Finishes what would otherwise be lost, then exits.
fn quit(app: &AppHandle) {
    static QUITTING: AtomicBool = AtomicBool::new(false);
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    // Off the UI thread, which the recording may need while it finishes.
    thread::spawn(move || {
        capture::stop_recording(&app);
        let started = Instant::now();
        // Only while quitting, and only if there is a recording to wait for.
        while capture::is_recording(&app) && started.elapsed() < SAVE_TIMEOUT {
            thread::sleep(Duration::from_millis(50));
        }
        note::flush(&app);
        app.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_follows_the_button() {
        let status = Status::default();
        let hidden = labels(status);
        assert_eq!(
            (hidden.visibility, hidden.pause),
            ("Show button", "Pause for 1 hour")
        );
        assert!(hidden.visibility_enabled && hidden.pause_enabled);
        let shown = labels(Status {
            shown: true,
            ..status
        });
        assert_eq!(shown.visibility, "Hide button");
        let paused = labels(Status {
            paused: true,
            ..status
        });
        assert_eq!(paused.pause, "Resume");
        assert!(!paused.visibility_enabled && paused.pause_enabled);
        let recording = labels(Status {
            shown: true,
            recording: true,
            ..status
        });
        assert!(!recording.visibility_enabled && !recording.pause_enabled);
        assert_eq!(recording.tooltip, "Assistive Button: recording");
    }

    #[test]
    fn the_icon_is_a_black_disc_with_a_light_rim() {
        let pixels = icon_pixels(32);
        assert_eq!(pixels.len(), 32 * 32 * 4);
        let at = |x: usize, y: usize| &pixels[(y * 32 + x) * 4..][..4];
        assert_eq!(at(0, 0), [0, 0, 0, 0]);
        assert_eq!(at(16, 16), [0, 0, 0, 255]);
        // Just inside the left side of the circle.
        assert_eq!(at(2, 16), [235, 235, 235, 255]);
    }
}

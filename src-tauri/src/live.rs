//! States that last, such as a muted microphone. While one is on, the button
//! stays out and the UI draws it on the button.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::report::log_error;
use crate::stage::Stage;
use crate::timer::{Timer, View};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub mic_muted: bool,
    pub timer: Option<View>,
}

/// Only what has no other home. The timer is asked each time, because the time
/// it has left is out of date as soon as it is read.
#[derive(Default)]
pub struct Live {
    mic_muted: AtomicBool,
}

/// The state as it is right now.
fn status(app: &AppHandle) -> Status {
    Status {
        mic_muted: app.state::<Live>().mic_muted.load(Ordering::Relaxed),
        timer: app.state::<Timer>().view(),
    }
}

/// Tells the UI, and keeps the button out for as long as `active`.
fn publish(app: &AppHandle, reason: &str, active: bool) {
    app.state::<Stage>().set_live(reason, active);
    if let Err(error) = app.emit("status", status(app)) {
        log_error!("could not report the status: {error}");
    }
}

pub fn set_mic_muted(app: &AppHandle, muted: bool) {
    app.state::<Live>()
        .mic_muted
        .store(muted, Ordering::Relaxed);
    publish(app, "mic", muted);
}

/// The focus timer started, moved to its next phase or ended.
pub fn timer_changed(app: &AppHandle) {
    let active = app.state::<Timer>().view().is_some();
    publish(app, "timer", active);
}

/// The current state, for a UI that has just loaded.
#[tauri::command]
pub fn live_status(app: AppHandle) -> Status {
    status(&app)
}

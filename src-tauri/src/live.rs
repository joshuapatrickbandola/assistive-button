//! States that last, such as a muted microphone. While one is on, the button
//! stays out and the UI draws it on the button.

use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::stage::Stage;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub mic_muted: bool,
}

#[derive(Default)]
pub struct Live(Mutex<Status>);

impl Live {
    fn lock(&self) -> MutexGuard<'_, Status> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// Tells the UI, and keeps the button out for as long as `active`.
fn publish(app: &AppHandle, reason: &str, active: bool, status: Status) {
    app.state::<Stage>().set_live(reason, active);
    if let Err(error) = app.emit("status", status) {
        eprintln!("could not report the status: {error}");
    }
}

pub fn set_mic_muted(app: &AppHandle, muted: bool) {
    let status = {
        let live = app.state::<Live>();
        let mut status = live.lock();
        status.mic_muted = muted;
        status.clone()
    };
    publish(app, "mic", muted, status);
}

/// The current state, for a UI that has just loaded.
#[tauri::command]
pub fn live_status(live: State<'_, Live>) -> Status {
    live.lock().clone()
}

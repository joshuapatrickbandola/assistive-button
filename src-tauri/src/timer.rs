//! The focus timer: a stretch of work, then a break, then done. Its thread sleeps
//! until a stretch ends or the timer is stopped, so nothing ticks in between.
//! The UI counts down on its own while the button shows the time.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{live, system};

/// The shortest and longest stretch, in minutes.
const LIMITS: (f64, f64) = (0.1, 180.0);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Focus,
    Break,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lengths {
    pub focus_minutes: f64,
    pub break_minutes: f64,
}

impl Lengths {
    fn of(self, phase: Phase) -> Duration {
        let minutes = match phase {
            Phase::Focus => self.focus_minutes,
            Phase::Break => self.break_minutes,
        };
        let minutes = if minutes.is_finite() {
            minutes.clamp(LIMITS.0, LIMITS.1)
        } else {
            LIMITS.0
        };
        Duration::from_secs_f64(minutes * 60.0)
    }
}

/// What follows a phase, and what to say as it ends.
fn after(phase: Phase) -> (Option<Phase>, &'static str, &'static str) {
    match phase {
        Phase::Focus => (Some(Phase::Break), "Focus time is over", "Take a break."),
        Phase::Break => (None, "Break is over", "The focus timer has finished."),
    }
}

/// The running phase as the UI needs it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub phase: Phase,
    /// Seconds left when this was sent.
    pub remaining: f64,
    /// Seconds the phase lasts.
    pub total: f64,
}

#[derive(Default)]
struct Inner {
    /// Ends the running timer's thread.
    stop: Option<Sender<()>>,
    /// The current phase and when it ends.
    current: Option<(Phase, Instant, Duration)>,
}

#[derive(Default)]
pub struct Timer(Mutex<Inner>);

impl Timer {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn view(&self) -> Option<View> {
        let (phase, ends, total) = self.lock().current?;
        Some(View {
            phase,
            remaining: ends.saturating_duration_since(Instant::now()).as_secs_f64(),
            total: total.as_secs_f64(),
        })
    }
}

/// True once `stop` was asked for; false when `length` has passed.
fn wait(stop: &Receiver<()>, length: Duration) -> bool {
    !matches!(stop.recv_timeout(length), Err(RecvTimeoutError::Timeout))
}

fn run(app: AppHandle, lengths: Lengths, stop: Receiver<()>) {
    let mut phase = Phase::Focus;
    loop {
        let length = lengths.of(phase);
        {
            let timer = app.state::<Timer>();
            let mut inner = timer.lock();
            // Stopped between phases.
            if stop.try_recv().is_ok() {
                return;
            }
            inner.current = Some((phase, Instant::now() + length, length));
        }
        live::timer_changed(&app);
        if wait(&stop, length) {
            return;
        }
        let (next, title, detail) = after(phase);
        system::alert_sound();
        crate::capture::notify(&app, title, detail);
        match next {
            Some(next) => phase = next,
            None => break,
        }
    }
    {
        let timer = app.state::<Timer>();
        let mut inner = timer.lock();
        // Stopped while the last notice was going up: a newer timer may be
        // running by now, and its state is not ours to clear.
        if stop.try_recv().is_ok() {
            return;
        }
        inner.current = None;
        inner.stop = None;
    }
    live::timer_changed(&app);
}

#[tauri::command]
pub fn timer_active(timer: State<'_, Timer>) -> bool {
    timer.lock().stop.is_some()
}

/// Starts the timer, or stops it if it is running.
#[tauri::command]
pub async fn timer_toggle(app: AppHandle, lengths: Lengths) {
    let stopped = {
        let timer = app.state::<Timer>();
        let mut inner = timer.lock();
        match inner.stop.take() {
            Some(stop) => {
                let _ = stop.send(());
                inner.current = None;
                true
            }
            None => {
                let (sender, receiver) = mpsc::channel();
                inner.stop = Some(sender);
                let app = app.clone();
                thread::spawn(move || run(app, lengths, receiver));
                false
            }
        }
    };
    if stopped {
        live::timer_changed(&app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTHS: Lengths = Lengths {
        focus_minutes: 25.0,
        break_minutes: 5.0,
    };

    #[test]
    fn focus_leads_to_a_break_and_the_break_ends_it() {
        assert_eq!(after(Phase::Focus).0, Some(Phase::Break));
        assert_eq!(after(Phase::Break).0, None);
    }

    #[test]
    fn lengths_come_from_the_settings_within_limits() {
        assert_eq!(LENGTHS.of(Phase::Focus), Duration::from_secs(25 * 60));
        assert_eq!(LENGTHS.of(Phase::Break), Duration::from_secs(5 * 60));
        let odd = Lengths {
            focus_minutes: -3.0,
            break_minutes: 10_000.0,
        };
        assert_eq!(odd.of(Phase::Focus), Duration::from_secs(6));
        assert_eq!(odd.of(Phase::Break), Duration::from_secs(180 * 60));
        let broken = Lengths {
            focus_minutes: f64::NAN,
            break_minutes: f64::INFINITY,
        };
        assert_eq!(broken.of(Phase::Focus), Duration::from_secs(6));
    }

    #[test]
    fn waiting_ends_early_only_when_stopped() {
        let (stop, receiver) = mpsc::channel();
        assert!(!wait(&receiver, Duration::from_millis(5)));
        stop.send(()).unwrap();
        assert!(wait(&receiver, Duration::from_secs(60)));
        drop(stop);
        assert!(wait(&receiver, Duration::from_secs(60)));
    }
}

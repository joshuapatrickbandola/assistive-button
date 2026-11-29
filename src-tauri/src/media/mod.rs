//! Music and volume. A thread talks to Windows only while something is watching
//! (the panel, or the button's progress ring). It sleeps until Windows reports a
//! change or a command arrives, so nothing is ever polled.

mod session;
mod volume;

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use volume::Level;

use crate::report::log_error;

/// Players report one change as a burst of events.
const SETTLE: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Toggle,
    Next,
    Previous,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub player: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_previous: bool,
    /// Seconds into the track when this was read.
    pub position: f64,
    /// Seconds; zero if the player does not say.
    pub duration: f64,
    /// Changes when the album art does; `None` if there is none.
    pub art: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub track: Option<Track>,
    pub volume: Option<Level>,
}

#[derive(Debug)]
enum Message {
    /// Windows reported a change.
    Changed,
    Command(Command),
    SetVolume(f32),
    SetMuted(bool),
    Stop,
}

#[derive(Default)]
struct Inner {
    /// Who wants updates. The thread runs while this is not empty.
    watchers: BTreeSet<&'static str>,
    sender: Option<Sender<Message>>,
    snapshot: Snapshot,
    art: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Media(Mutex<Inner>);

impl Media {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn send(&self, message: Message) {
        if let Some(sender) = &self.lock().sender {
            let _ = sender.send(message);
        }
    }
}

/// Starts or stops sending `media` events on behalf of `watcher`.
pub fn watch(app: &AppHandle, watcher: &'static str, wanted: bool) {
    let media = app.state::<Media>();
    let mut inner = media.lock();
    if wanted {
        inner.watchers.insert(watcher);
        if inner.sender.is_none() {
            let (sender, receiver) = mpsc::channel();
            inner.sender = Some(sender.clone());
            let app = app.clone();
            thread::spawn(move || {
                if let Err(error) = run(&app, sender, receiver) {
                    log_error!("media controls stopped: {error}");
                }
            });
        } else if let Some(sender) = &inner.sender {
            let _ = sender.send(Message::Changed);
        }
    } else {
        inner.watchers.remove(watcher);
        if inner.watchers.is_empty()
            && let Some(sender) = inner.sender.take()
        {
            let _ = sender.send(Message::Stop);
            inner.snapshot = Snapshot::default();
            inner.art = None;
        }
    }
}

fn run(
    app: &AppHandle,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
) -> windows::core::Result<()> {
    wasapi::initialize_mta().ok()?;
    let notify: session::Notify = {
        let sender = Mutex::new(sender);
        Arc::new(move || {
            if let Ok(sender) = sender.lock() {
                let _ = sender.send(Message::Changed);
            }
        })
    };
    // Either half works without the other.
    let mut players = session::Players::new(notify.clone())
        .map_err(|error| log_error!("no media controls: {error}"))
        .ok();
    let mut volume = volume::Volume::new(notify)
        .map_err(|error| log_error!("no volume control: {error}"))
        .ok();

    publish(app, &mut players, &mut volume);
    loop {
        let Ok(mut message) = receiver.recv() else {
            return Ok(());
        };
        // Acts on everything that has piled up, then reports once.
        loop {
            let result = match message {
                Message::Stop => return Ok(()),
                Message::Changed => Ok(()),
                Message::Command(command) => {
                    players.as_mut().map_or(Ok(()), |p| p.control(command))
                }
                Message::SetVolume(level) => volume.as_mut().map_or(Ok(()), |v| v.set_level(level)),
                Message::SetMuted(muted) => volume.as_mut().map_or(Ok(()), |v| v.set_muted(muted)),
            };
            if let Err(error) = result {
                log_error!("media command failed: {error}");
            }
            match receiver.recv_timeout(SETTLE) {
                Ok(next) => message = next,
                Err(_) => break,
            }
        }
        publish(app, &mut players, &mut volume);
    }
}

fn publish(
    app: &AppHandle,
    players: &mut Option<session::Players>,
    volume: &mut Option<volume::Volume>,
) {
    let read = players.as_mut().and_then(session::Players::read);
    let (track, art) = match read {
        Some((mut track, art)) => {
            track.art = art.as_deref().map(art_key);
            (Some(track), art)
        }
        None => (None, None),
    };
    let snapshot = Snapshot {
        track,
        volume: volume.as_mut().and_then(|v| v.read().ok()),
    };
    {
        let media = app.state::<Media>();
        let mut inner = media.lock();
        // Stopped while reading: nobody is listening any more.
        if inner.sender.is_none() {
            return;
        }
        inner.snapshot = snapshot.clone();
        inner.art = art;
    }
    if let Err(error) = app.emit("media", snapshot) {
        log_error!("could not report the media state: {error}");
    }
}

fn art_key(art: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    art.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A readable name for the app behind a media session, from its identifier:
/// `Spotify.exe`, or `Publisher.App_hash!Entry` for Store apps.
fn player_name(source: &str) -> String {
    let lower = source.to_lowercase();
    for (part, name) in [
        ("spotify", "Spotify"),
        ("msedge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("firefox", "Firefox"),
        ("zunemusic", "Media Player"),
        ("vlc", "VLC"),
    ] {
        if lower.contains(part) {
            return name.to_owned();
        }
    }
    let name = source.rsplit(['\\', '!']).next().unwrap_or(source);
    let name = name
        .strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name);
    // Some apps, Firefox among them, identify themselves only by a hex number.
    let opaque = name.len() >= 12 && name.chars().all(|c| c.is_ascii_hexdigit());
    if name.is_empty() || opaque || name.eq_ignore_ascii_case("app") {
        "Media player".to_owned()
    } else {
        name.to_owned()
    }
}

/// Where a track is now. Players report a position only now and then, so while
/// one is playing the time since that report is added. Times are in 100ns units.
fn progress(reported: f64, reported_at: i64, now: i64, playing: bool, duration: f64) -> f64 {
    let mut position = reported;
    // A report from the distant past means the player never set the time.
    let age = (now - reported_at) as f64 / 1e7;
    if playing && (0.0..86_400.0).contains(&age) {
        position += age;
    }
    if duration > 0.0 {
        position.clamp(0.0, duration)
    } else {
        position.max(0.0)
    }
}

/// The button's progress ring needs updates while the button is out.
#[tauri::command]
pub fn media_watch_ring(app: AppHandle, active: bool) {
    watch(&app, "ring", active);
}

/// The latest state, for a view that has just opened.
#[tauri::command]
pub fn media_state(media: State<'_, Media>) -> Snapshot {
    media.lock().snapshot.clone()
}

/// The current album art, as the player supplies it (usually JPEG or PNG).
#[tauri::command]
pub fn media_art(media: State<'_, Media>) -> tauri::ipc::Response {
    tauri::ipc::Response::new(media.lock().art.clone().unwrap_or_default())
}

#[tauri::command]
pub fn media_command(media: State<'_, Media>, command: Command) {
    media.send(Message::Command(command));
}

#[tauri::command]
pub fn media_set_volume(media: State<'_, Media>, level: f32) {
    media.send(Message::SetVolume(level));
}

#[tauri::command]
pub fn media_set_muted(media: State<'_, Media>, muted: bool) {
    media.send(Message::SetMuted(muted));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_players_from_their_identifiers() {
        for (source, name) in [
            ("Spotify.exe", "Spotify"),
            ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"),
            ("MSEdge", "Microsoft Edge"),
            ("Chrome", "Google Chrome"),
            (
                "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
                "Media Player",
            ),
            (r"C:\Players\foobar2000.exe", "foobar2000"),
            ("308046B0AF4A39CB", "Media player"),
            ("Publisher.Thing_abc!App", "Media player"),
            ("", "Media player"),
        ] {
            assert_eq!(player_name(source), name, "{source}");
        }
    }

    #[test]
    fn position_moves_on_only_while_playing() {
        let second = 10_000_000;
        assert_eq!(progress(30.0, 0, 5 * second, true, 200.0), 35.0);
        assert_eq!(progress(30.0, 0, 5 * second, false, 200.0), 30.0);
        assert_eq!(progress(199.0, 0, 5 * second, true, 200.0), 200.0);
        assert_eq!(progress(30.0, 0, 5 * second, true, 0.0), 35.0);
        // No timestamp, or one from the future.
        assert_eq!(progress(30.0, 0, 400_000 * second, true, 200.0), 30.0);
        assert_eq!(progress(30.0, 9 * second, 5 * second, true, 200.0), 30.0);
    }

    #[test]
    fn art_keys_follow_the_picture() {
        assert_eq!(art_key(b"one"), art_key(b"one"));
        assert_ne!(art_key(b"one"), art_key(b"two"));
    }
}

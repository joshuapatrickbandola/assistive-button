//! What is playing, through Windows' media controls (the System Media Transport
//! Controls). Any player that appears in the Windows volume flyout works, with
//! no account or sign-in.

use std::sync::Arc;

use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::core::Result;

use super::{Command, Track, player_name, progress};

/// Anything larger is not a sensible piece of album art.
const LARGEST_ART: u64 = 8 * 1024 * 1024;

/// Called whenever something may have changed.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

/// The session Windows considers current, with its change events. Dropping it
/// stops the events.
struct Watched {
    session: Session,
    tokens: [i64; 3],
}

impl Watched {
    fn new(session: Session, notify: &Notify) -> Result<Self> {
        let media = notify.clone();
        let playback = notify.clone();
        let timeline = notify.clone();
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                media();
                Ok(())
            }))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                playback();
                Ok(())
            }))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                timeline();
                Ok(())
            }))?,
        ];
        Ok(Self { session, tokens })
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

pub struct Players {
    manager: Manager,
    token: i64,
    watched: Option<Watched>,
    notify: Notify,
}

impl Players {
    /// The calling thread must be in a multithreaded apartment.
    pub fn new(notify: Notify) -> Result<Self> {
        let manager = Manager::RequestAsync()?.join()?;
        let changed = notify.clone();
        let token = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            changed();
            Ok(())
        }))?;
        Ok(Self {
            manager,
            token,
            watched: None,
            notify,
        })
    }

    /// The current session, watched for changes.
    fn current(&mut self) -> Option<&Session> {
        let session = self.manager.GetCurrentSession().ok();
        let same = match (&session, &self.watched) {
            (Some(new), Some(old)) => *new == old.session,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.watched = session.and_then(|s| Watched::new(s, &self.notify).ok());
        }
        self.watched.as_ref().map(|watched| &watched.session)
    }

    /// What is playing now and its album art. `None` without a player.
    pub fn read(&mut self) -> Option<(Track, Option<Vec<u8>>)> {
        let session = self.current()?.clone();
        read_session(&session).ok()
    }

    pub fn control(&mut self, command: Command) -> Result<()> {
        let Some(session) = self.current() else {
            return Ok(());
        };
        let request = match command {
            Command::Toggle => session.TryTogglePlayPauseAsync()?,
            Command::Next => session.TrySkipNextAsync()?,
            Command::Previous => session.TrySkipPreviousAsync()?,
        };
        request.join()?;
        Ok(())
    }
}

impl Drop for Players {
    fn drop(&mut self) {
        let _ = self.manager.RemoveCurrentSessionChanged(self.token);
    }
}

fn read_session(session: &Session) -> Result<(Track, Option<Vec<u8>>)> {
    let source = session.SourceAppUserModelId()?.to_string();
    let info = session.GetPlaybackInfo()?;
    let controls = info.Controls()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    // A player may not have described the track yet.
    let properties = session
        .TryGetMediaPropertiesAsync()
        .and_then(|request| request.join())
        .ok();
    let text = |value: Option<windows::core::Result<windows::core::HSTRING>>| {
        value
            .and_then(|value| value.ok())
            .map_or_else(String::new, |value| value.to_string())
    };
    let art = properties
        .as_ref()
        .and_then(|p| p.Thumbnail().ok())
        .and_then(|thumbnail| read_art(&thumbnail).ok().flatten());

    let (mut position, mut duration) = (0.0, 0.0);
    if let Ok(timeline) = session.GetTimelineProperties() {
        let seconds = |ticks: i64| ticks as f64 / 1e7;
        let start = timeline.StartTime()?.Duration;
        duration = seconds(timeline.EndTime()?.Duration - start);
        position = progress(
            seconds(timeline.Position()?.Duration - start),
            timeline.LastUpdatedTime()?.UniversalTime,
            now_universal(),
            playing,
            duration,
        );
    }

    let track = Track {
        player: player_name(&source),
        title: text(properties.as_ref().map(|p| p.Title())),
        artist: text(properties.as_ref().map(|p| p.Artist())),
        playing,
        can_toggle: controls.IsPlayPauseToggleEnabled()?,
        can_next: controls.IsNextEnabled()?,
        can_previous: controls.IsPreviousEnabled()?,
        position,
        duration,
        art: None,
    };
    Ok((track, art))
}

/// Now, as Windows' `DateTime` counts it: 100ns units since 1601.
fn now_universal() -> i64 {
    const UNIX_EPOCH: i64 = 116_444_736_000_000_000;
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| UNIX_EPOCH + (since.as_nanos() / 100) as i64)
}

fn read_art(thumbnail: &IRandomAccessStreamReference) -> Result<Option<Vec<u8>>> {
    let stream = thumbnail.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > LARGEST_ART {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let loaded = reader.LoadAsync(size as u32)?.join()?;
    let mut bytes = vec![0; loaded as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}

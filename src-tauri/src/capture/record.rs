//! Records a monitor, or part of it, with audio into an MP4 file.
//!
//! One thread owns the audio devices and the encoder. Two things keep sound and
//! picture together:
//! - Windows sends a frame only when the screen changes, but the encoder needs
//!   them at a steady rate, so the latest picture is sent on a fixed beat.
//! - Audio devices can go quiet, so the [`Mixer`] makes the sound continuous.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
    VideoSettingsSubType,
};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

use super::audio::{Kind, Source};
use super::mixer::{Mixer, RATE};
use super::platform;
use crate::edge::Rect;
use crate::report::log_error;

const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(5);
/// Audio is held back this long, so late packets can still take their place.
const AUDIO_DELAY: u64 = RATE / 5;
/// The H.264 encoder rejects very small pictures.
const SMALLEST_SIDE: u32 = 64;
type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many bits the picture is given: more is sharper and makes larger files.
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

/// Bits per second for video of this size and rate. Medium is about 8 Mbit/s for
/// 1080p at 30 frames a second.
fn bitrate(width: i32, height: i32, fps: u32, quality: Quality) -> u32 {
    let per_pixel_per_frame = match quality {
        Quality::Low => 0.07,
        Quality::Medium => 0.13,
        Quality::High => 0.22,
    };
    (f64::from(width * height) * f64::from(fps) * per_pixel_per_frame) as u32
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub system_audio: bool,
    pub microphone: bool,
    pub fps: u32,
    #[serde(default)]
    pub quality: Quality,
}

pub struct Job {
    /// `HMONITOR` of the monitor to record.
    pub monitor: isize,
    /// The part of the monitor to record, in its own physical pixels.
    pub area: Rect,
    pub options: Options,
    pub path: PathBuf,
}

/// How a finished recording went.
pub struct Summary {
    pub duration: Duration,
    /// Audio that was asked for but could not be recorded.
    pub missing_audio: Vec<&'static str>,
}

/// The part to record: inside the monitor, with the even sides video needs.
/// `None` if that leaves too little.
pub fn video_area(area: Rect, width: u32, height: u32) -> Option<Rect> {
    let fit = |start: i32, length: i32, limit: u32| {
        let limit = limit as i32;
        let from = start.clamp(0, limit);
        let to = start.saturating_add(length).clamp(0, limit);
        let mut length = (to - from).max(0) / 2 * 2;
        let mut from = from;
        // A thin selection is widened rather than refused.
        if length > 0 && length < SMALLEST_SIDE as i32 {
            length = (SMALLEST_SIDE as i32).min(limit / 2 * 2);
            from = from.min(limit - length);
        }
        (from, length)
    };
    let (x, width) = fit(area.x, area.width, width);
    let (y, height) = fit(area.y, area.height, height);
    (width >= SMALLEST_SIDE as i32 && height >= SMALLEST_SIDE as i32).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// The newest picture from the screen: BGRA with the bottom row first, as the
/// encoder wants it.
#[derive(Default)]
struct Latest {
    picture: Vec<u8>,
    /// The monitor went away.
    closed: bool,
}

type Shared = Arc<Mutex<Latest>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Latest> {
    shared.lock().unwrap_or_else(|error| error.into_inner())
}

struct Screen {
    area: Rect,
    shared: Shared,
    scratch: Vec<u8>,
}

impl GraphicsCaptureApiHandler for Screen {
    type Flags = (Rect, Shared);
    type Error = Error;

    fn new(context: Context<Self::Flags>) -> Result<Self, Error> {
        let (area, shared) = context.flags;
        Ok(Self {
            area,
            shared,
            scratch: Vec::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _: InternalCaptureControl,
    ) -> Result<(), Error> {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.area;
        // The resolution can change while recording; such frames are skipped.
        if (x + width) as u32 > frame.width() || (y + height) as u32 > frame.height() {
            return Ok(());
        }
        let buffer =
            frame.buffer_crop(x as u32, y as u32, (x + width) as u32, (y + height) as u32)?;
        let row = width as usize * 4;
        let pixels = buffer.as_nopadding_buffer(&mut self.scratch);
        let mut latest = lock(&self.shared);
        latest.picture.resize(pixels.len(), 0);
        for (target, source) in latest
            .picture
            .chunks_exact_mut(row)
            .zip(pixels.chunks_exact(row).rev())
        {
            target.copy_from_slice(source);
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Error> {
        lock(&self.shared).closed = true;
        Ok(())
    }
}

/// Records until `stop` is set. `started` is called once the first picture is in.
/// This blocks, and needs a thread of its own.
pub fn run(job: Job, stop: &AtomicBool, started: impl FnOnce()) -> Result<Summary, String> {
    record(job, stop, started).map_err(|error| error.to_string())
}

fn record(job: Job, stop: &AtomicBool, started: impl FnOnce()) -> Result<Summary, Error> {
    wasapi::initialize_mta().ok()?;
    let (area, fps) = (job.area, job.options.fps.clamp(5, 60));

    let mut sources = Vec::new();
    let mut missing_audio = Vec::new();
    for (wanted, kind) in [
        (job.options.system_audio, Kind::System),
        (job.options.microphone, Kind::Microphone),
    ] {
        if !wanted {
            continue;
        }
        match Source::open(kind) {
            Ok(source) => sources.push(source),
            // A missing device should not stop the recording.
            Err(error) => {
                log_error!("could not record {}: {error}", kind.name());
                missing_audio.push(kind.name());
            }
        }
    }

    let bitrate = bitrate(area.width, area.height, fps, job.options.quality);
    let mut encoder = VideoEncoder::new(
        VideoSettingsBuilder::new(area.width as u32, area.height as u32)
            // The library's default, HEVC, does not play on every PC.
            .sub_type(VideoSettingsSubType::H264)
            .frame_rate(fps)
            .bitrate(bitrate),
        AudioSettingsBuilder::new().disabled(sources.is_empty()),
        ContainerSettingsBuilder::new(),
        &job.path,
    )?;

    let shared: Shared = Shared::default();
    let control = Screen::start_free_threaded(Settings::new(
        Monitor::from_raw_hmonitor(job.monitor as *mut _),
        CursorCaptureSettings::WithCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Custom(Duration::from_secs(1) / fps),
        DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        (area, shared.clone()),
    ))?;

    let waiting = Instant::now();
    while lock(&shared).picture.is_empty() {
        if waiting.elapsed() > FIRST_FRAME_TIMEOUT {
            let _ = control.stop();
            return Err("the screen did not deliver a picture".into());
        }
        thread::sleep(POLL);
    }

    // The same moment on both clocks: the beat's and the audio packets'.
    let start = Instant::now();
    let start_ticks = platform::performance_ticks();
    let mut mixer = Mixer::new(sources.len());
    let mut next_frame = 0u64;
    started();

    let result: Result<(), Error> = (|| {
        loop {
            let elapsed = start.elapsed();
            let stopping = stop.load(Ordering::Relaxed);
            let due = (elapsed.as_secs_f64() * f64::from(fps)) as u64;
            if due >= next_frame {
                let latest = lock(&shared);
                if latest.closed {
                    return Ok(());
                }
                // Frames that are overdue are skipped, which keeps the timing.
                encoder.send_frame_buffer(
                    &latest.picture,
                    (due * 10_000_000 / u64::from(fps)) as i64,
                )?;
                next_frame = due + 1;
            }
            if !sources.is_empty() {
                for (index, source) in sources.iter_mut().enumerate() {
                    source.drain(index, start_ticks, &mut mixer)?;
                }
                let now = (elapsed.as_secs_f64() * RATE as f64) as u64;
                // At the end everything is flushed, up to the last picture.
                let upto = if stopping {
                    now
                } else {
                    now.saturating_sub(AUDIO_DELAY)
                };
                let samples = mixer.take(upto);
                if !samples.is_empty() {
                    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
                    encoder.send_audio_buffer(&bytes, 0)?;
                }
            }
            if stopping {
                return Ok(());
            }
            thread::sleep(POLL);
        }
    })();

    let duration = start.elapsed();
    sources.iter().for_each(Source::stop);
    let _ = control.stop();
    // Finished even after an error, so that what was recorded can be played.
    let finished = encoder.finish();
    result?;
    finished?;
    Ok(Summary {
        duration,
        missing_audio,
    })
}

/// Removes a recording that failed before anything was written to it.
pub fn remove_if_empty(path: &Path) {
    if std::fs::metadata(path).is_ok_and(|file| file.len() == 0) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_quality_gets_more_bits() {
        let at = |quality| bitrate(1920, 1080, 30, quality);
        assert_eq!(at(Quality::Medium), 8_087_040);
        assert!(at(Quality::Low) < at(Quality::Medium));
        assert!(at(Quality::Medium) < at(Quality::High));
        // Options from before quality could be chosen still work.
        let options: Options =
            serde_json::from_str(r#"{"systemAudio":true,"microphone":false,"fps":30}"#).unwrap();
        assert_eq!(options.quality, Quality::Medium);
    }

    fn area(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn video_sides_are_even_and_stay_on_the_monitor() {
        assert_eq!(
            video_area(area(0, 0, 1920, 1080), 1920, 1080),
            Some(area(0, 0, 1920, 1080))
        );
        assert_eq!(
            video_area(area(11, 21, 301, 201), 1920, 1080),
            Some(area(11, 21, 300, 200))
        );
        assert_eq!(
            video_area(area(1800, 1000, 500, 500), 1920, 1080),
            Some(area(1800, 1000, 120, 80))
        );
        // A monitor with an odd height.
        assert_eq!(
            video_area(area(0, 0, 1366, 769), 1366, 769),
            Some(area(0, 0, 1366, 768))
        );
    }

    #[test]
    fn thin_selections_are_widened_and_empty_ones_refused() {
        assert_eq!(
            video_area(area(1900, 5, 10, 200), 1920, 1080),
            Some(area(1856, 5, 64, 200))
        );
        assert_eq!(video_area(area(10, 10, 0, 100), 1920, 1080), None);
        assert_eq!(video_area(area(5000, 10, 100, 100), 1920, 1080), None);
    }
}

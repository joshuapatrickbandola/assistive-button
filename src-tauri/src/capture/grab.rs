//! One frame of a monitor, through Windows Graphics Capture.

use std::sync::mpsc;
use std::time::Duration;

use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

use super::picture::Picture;

/// Windows delivers a first frame at once, even when nothing is moving.
const TIMEOUT: Duration = Duration::from_secs(3);

type Error = Box<dyn std::error::Error + Send + Sync>;

struct FirstFrame(Option<mpsc::Sender<Picture>>);

impl GraphicsCaptureApiHandler for FirstFrame {
    type Flags = mpsc::Sender<Picture>;
    type Error = Error;

    fn new(context: Context<Self::Flags>) -> Result<Self, Error> {
        Ok(Self(Some(context.flags)))
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Error> {
        if let Some(sender) = self.0.take() {
            let buffer = frame.buffer()?;
            let (width, height) = (buffer.width(), buffer.height());
            let mut scratch = Vec::new();
            let mut pixels = buffer.as_nopadding_buffer(&mut scratch).to_vec();
            // The screen has no transparency, whatever the alpha bytes say.
            pixels
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|pixel| pixel[3] = 255);
            let _ = sender.send(Picture {
                width,
                height,
                pixels,
            });
        }
        control.stop();
        Ok(())
    }
}

/// Captures the monitor with the given `HMONITOR` handle, without the cursor.
pub fn monitor(handle: isize) -> Result<Picture, String> {
    let monitor = Monitor::from_raw_hmonitor(handle as *mut _);
    let (sender, receiver) = mpsc::channel();
    let settings = Settings::new(
        monitor,
        CursorCaptureSettings::WithoutCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        sender,
    );
    let control = FirstFrame::start_free_threaded(settings).map_err(|error| error.to_string())?;
    let picture = receiver.recv_timeout(TIMEOUT);
    // Joins the capture thread, so nothing is left running.
    let _ = control.stop();
    picture.map_err(|_| "the screen did not deliver a picture".to_owned())
}

//! System audio and microphone capture through WASAPI, as 48kHz 16-bit stereo.
//! Windows converts from whatever the device really uses.

use std::collections::VecDeque;

use wasapi::{
    AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode,
    WaveFormat,
};

use super::mixer::{CHANNELS, Mixer, RATE};

/// How much the device buffers between polls, in 100ns units: 200ms.
const BUFFER: i64 = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// What the computer is playing.
    System,
    Microphone,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::System => "system audio",
            Kind::Microphone => "the microphone",
        }
    }
}

pub struct Source {
    client: AudioClient,
    capture: AudioCaptureClient,
    bytes: VecDeque<u8>,
}

impl Source {
    /// Starts capturing from the default device. The calling thread must have
    /// COM initialised.
    pub fn open(kind: Kind) -> Result<Self, wasapi::WasapiError> {
        // System audio is read back from the device that plays it ("loopback").
        let direction = match kind {
            Kind::System => Direction::Render,
            Kind::Microphone => Direction::Capture,
        };
        let device = DeviceEnumerator::new()?.get_default_device(direction)?;
        let mut client = device.get_iaudioclient()?;
        let format = WaveFormat::new(16, 16, SampleType::Int, RATE as usize, CHANNELS, None);
        let mode = StreamMode::PollingShared {
            autoconvert: true,
            buffer_duration_hns: BUFFER,
        };
        client.initialize_client(&format, Direction::Capture, mode, None)?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        Ok(Self {
            client,
            capture,
            bytes: VecDeque::new(),
        })
    }

    /// Moves everything captured so far into the mixer. `start` is the time of
    /// the recording's first picture, on the same clock as the packet times.
    pub fn drain(
        &mut self,
        index: usize,
        start: i64,
        mixer: &mut Mixer,
    ) -> Result<(), wasapi::WasapiError> {
        while self.capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            self.bytes.clear();
            let info = self.capture.read_from_device_to_deque(&mut self.bytes)?;
            let samples: Vec<i16> = self
                .bytes
                .make_contiguous()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&pair| i16::from_le_bytes(pair))
                .collect();
            let at =
                (!info.flags.timestamp_error).then(|| frames_since(start, info.timestamp as i64));
            mixer.add(index, at, &samples);
        }
        Ok(())
    }

    pub fn stop(&self) {
        let _ = self.client.stop_stream();
    }
}

/// Frames between two times in 100ns units.
fn frames_since(start: i64, time: i64) -> i64 {
    (i128::from(time - start) * i128::from(RATE) / 10_000_000) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_clock_ticks_to_frames() {
        assert_eq!(frames_since(5_000_000, 15_000_000), 48_000);
        assert_eq!(frames_since(10_000_000, 9_900_000), -480);
        // Hours into a recording, with a large clock value.
        let start = 9_000_000_000_000;
        assert_eq!(frames_since(start, start + 36_000_000_000), 172_800_000);
    }
}

//! Puts audio from several sources onto one timeline.
//!
//! The encoder times audio by counting samples, so what it receives must be
//! continuous. Sources are not: system audio sends nothing at all during
//! silence. Each packet is therefore placed by when it was captured, gaps stay
//! silent, and sources that overlap are added together. No devices here.

use std::collections::VecDeque;

pub const RATE: u64 = 48_000;
pub const CHANNELS: usize = 2;
/// A packet this close to where the last one ended continues it, so that jitter
/// in timestamps does not cause clicks.
const SNAP: u64 = RATE / 50;
/// A timestamp further ahead than this is treated as wrong.
const FURTHEST_AHEAD: u64 = RATE * 10;

#[derive(Default)]
pub struct Mixer {
    /// Mixed samples not yet taken, interleaved, starting at frame `taken`.
    pending: VecDeque<i32>,
    taken: u64,
    /// Where each source's last packet ended.
    ends: Vec<Option<u64>>,
}

impl Mixer {
    pub fn new(sources: usize) -> Self {
        Self {
            ends: vec![None; sources],
            ..Self::default()
        }
    }

    /// Adds interleaved stereo captured at frame `at`, counted from the start of
    /// the recording. It is negative for sound from before the start. Without a
    /// time, the packet follows the source's last one.
    pub fn add(&mut self, source: usize, at: Option<i64>, samples: &[i16]) {
        let frames = (samples.len() / CHANNELS) as u64;
        let expected = self.ends[source];
        let fallback = expected.unwrap_or(self.taken) as i64;
        let mut at = at.unwrap_or(fallback);
        if at > (self.taken + FURTHEST_AHEAD) as i64 {
            at = fallback;
        }
        if let Some(expected) = expected
            && at.abs_diff(expected as i64) <= SNAP
        {
            at = expected as i64;
        }
        let end = (at + frames as i64).max(0) as u64;
        self.ends[source] = Some(end);

        // Whatever falls before what has already been taken is too late.
        let skip = (self.taken as i64 - at).clamp(0, frames as i64) as u64;
        if skip == frames {
            return;
        }
        let offset = ((at + skip as i64) as u64 - self.taken) as usize * CHANNELS;
        let wanted = &samples[skip as usize * CHANNELS..frames as usize * CHANNELS];
        if self.pending.len() < offset + wanted.len() {
            self.pending.resize(offset + wanted.len(), 0);
        }
        for (slot, &sample) in self.pending.range_mut(offset..).zip(wanted) {
            *slot += i32::from(sample);
        }
    }

    /// Everything up to frame `upto` that has not been taken yet, with silence
    /// where nothing arrived.
    pub fn take(&mut self, upto: u64) -> Vec<i16> {
        let frames = upto.saturating_sub(self.taken);
        let length = frames as usize * CHANNELS;
        let have = length.min(self.pending.len());
        let mut out: Vec<i16> = self
            .pending
            .drain(..have)
            .map(|sample| sample.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16)
            .collect();
        out.resize(length, 0);
        self.taken += frames;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(frames: usize, value: i16) -> Vec<i16> {
        vec![value; frames * CHANNELS]
    }

    /// The left channel of the given frames.
    fn left(samples: &[i16], frames: &[usize]) -> Vec<i16> {
        frames.iter().map(|&f| samples[f * CHANNELS]).collect()
    }

    #[test]
    fn silence_fills_the_gaps() {
        let mut mixer = Mixer::new(1);
        mixer.add(0, Some(10_000), &packet(100, 7));
        let out = mixer.take(20_000);
        assert_eq!(out.len(), 40_000);
        assert_eq!(
            left(&out, &[0, 9_999, 10_000, 10_099, 10_100]),
            [0, 0, 7, 7, 0]
        );
    }

    #[test]
    fn nothing_at_all_is_all_silence_of_the_right_length() {
        let mut mixer = Mixer::new(0);
        assert_eq!(mixer.take(480).len(), 960);
        assert_eq!(mixer.take(480).len(), 0);
        assert_eq!(mixer.take(960).len(), 960);
    }

    #[test]
    fn jitter_does_not_leave_clicks_but_real_gaps_remain() {
        let mut mixer = Mixer::new(1);
        mixer.add(0, Some(0), &packet(480, 5));
        // 3ms late by its timestamp: still continuous.
        mixer.add(0, Some(624), &packet(480, 5));
        // 100ms later: a real gap.
        mixer.add(0, Some(5_760), &packet(480, 5));
        let out = mixer.take(6_240);
        assert_eq!(
            left(&out, &[479, 480, 959, 960, 5_759, 5_760]),
            [5, 5, 5, 0, 0, 5]
        );
    }

    #[test]
    fn sources_are_added_together_and_clipped() {
        let mut mixer = Mixer::new(2);
        mixer.add(0, Some(0), &packet(100, 20_000));
        mixer.add(1, Some(50), &packet(100, 20_000));
        let out = mixer.take(150);
        assert_eq!(
            left(&out, &[0, 50, 99, 100, 149]),
            [20_000, i16::MAX, i16::MAX, 20_000, 20_000]
        );
    }

    #[test]
    fn late_and_early_sound_is_trimmed() {
        let mut mixer = Mixer::new(2);
        // Half of this was captured before the recording began.
        mixer.add(0, Some(-50), &packet(100, 3));
        assert_eq!(left(&mixer.take(100), &[0, 49, 50]), [3, 3, 0]);
        // Entirely in the past.
        mixer.add(1, Some(10), &packet(20, 9));
        assert!(mixer.take(200).iter().all(|&sample| sample == 0));
    }

    #[test]
    fn missing_or_absurd_timestamps_follow_on() {
        let mut mixer = Mixer::new(1);
        mixer.add(0, None, &packet(10, 1));
        mixer.add(0, None, &packet(10, 2));
        mixer.add(0, Some(i64::from(u32::MAX)), &packet(10, 3));
        assert_eq!(left(&mixer.take(40), &[0, 10, 20, 30]), [1, 2, 3, 0]);
    }
}

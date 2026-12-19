//! One streaming source per track. Starting and stopping are driven by
//! navigation, while fades, notes and echoes run on the audio sample clock.
use super::{
    level::Level,
    score::{RATE, Score},
};
use rodio::Source;
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Music {
    #[default]
    All,
    Menu,
    Off,
}

impl Music {
    /// Both games used a negative boolean named music_off in older profiles.
    pub fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Mode(Music),
            Disabled(bool),
        }
        Ok(match Saved::deserialize(d)? {
            Saved::Mode(mode) => mode,
            Saved::Disabled(true) => Self::Off,
            Saved::Disabled(false) => Self::All,
        })
    }

    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Menu,
            Self::Menu => Self::Off,
            Self::Off => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Menu => "menu",
            Self::Off => "off",
        }
    }

    pub fn track(self, track: Track) -> Option<Track> {
        match self {
            Self::All => Some(track),
            Self::Menu if track == Track::Menu => Some(track),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Menu,
    WickShift,
    LastBid,
}

#[derive(Default)]
pub(super) struct Control {
    pub stop: AtomicBool,
    pub duck: AtomicBool,
}

const RELEASE: usize = RATE / 12;
const FADE_IN: usize = 7 * RATE / 1000;

pub(super) struct Stream {
    samples: Box<dyn Iterator<Item = f32> + Send + Sync>,
    control: Arc<Control>,
    head: usize,
    tail: usize,
    duck: f32,
    attack: usize,
}

impl Stream {
    pub(super) fn new(track: Track, control: Arc<Control>) -> Self {
        let samples: Box<dyn Iterator<Item = f32> + Send + Sync> = match track {
            Track::Menu => Box::new(Score::new()),
            Track::WickShift | Track::LastBid => Box::new(Level::new(track == Track::WickShift)),
        };
        Self {
            samples,
            control,
            head: 0,
            tail: RELEASE,
            duck: 0.,
            attack: 0,
        }
    }
}

impl Iterator for Stream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.control.stop.load(Ordering::Relaxed) {
            self.tail = self.tail.checked_sub(1)?;
        }
        // Give a chime room over the accompaniment. Repeated taps extend
        // the dip instead of stacking volume reductions or restarting a bar.
        if self.control.duck.load(Ordering::Relaxed) {
            self.control.duck.store(false, Ordering::Relaxed);
            self.attack = RATE / 100;
        }
        if self.attack > 0 {
            self.attack -= 1;
            self.duck = (self.duck + 0.36 / (RATE / 100) as f32).min(0.36);
        } else if self.duck > 0.00001 {
            self.duck *= 1. - 1. / (RATE as f32 * 0.22);
        }
        // The circular menu echo can start mid-note. Ramp only on entry.
        let fade_in = self.head as f32 / FADE_IN as f32;
        self.head = (self.head + 1).min(FADE_IN);
        let gain = fade_in * (1. - self.duck) * self.tail as f32 / RELEASE as f32;
        Some(self.samples.next()? * gain)
    }
}

impl Source for Stream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(1).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE as u32).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_track_ducks_and_stops_with_a_short_fade() {
        for track in [Track::Menu, Track::WickShift, Track::LastBid] {
            let control = Arc::new(Control::default());
            let mut stream = Stream::new(track, control.clone());
            assert_eq!(stream.next(), Some(0.));
            assert!(stream.by_ref().take(RATE / 4).any(|s| s.abs() > 0.001));
            control.duck.store(true, Ordering::Relaxed);
            stream.by_ref().take(RATE / 100).for_each(drop);
            assert!(stream.duck > 0.35 && stream.duck <= 0.36);
            stream.by_ref().take(RATE).for_each(drop);
            assert!(stream.duck < 0.005);
            control.stop.store(true, Ordering::Relaxed);
            let fade: Vec<_> = stream.take(RELEASE + 1).collect();
            assert_eq!(fade.len(), RELEASE);
            assert_eq!(fade.last(), Some(&0.));
        }
    }
}

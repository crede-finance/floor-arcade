//! A single device mixes short feedback cues and an optional menu score.
//! Opening a device is best effort. Muted sessions never need a sound driver.
mod score;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source, buffer::SamplesBuffer};
use score::Score;
use std::{f32::consts::TAU, num::NonZero};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Copy)]
pub enum Cue {
    Tap,
    Lock,
    Miss,
    Win,
}

fn chime(cue: Cue) -> Vec<f32> {
    let notes: &[f32] = match cue {
        Cue::Tap => &[523.25],
        Cue::Lock => &[392., 523.25],
        Cue::Miss => &[329.63, 293.66],
        Cue::Win => &[392., 493.88, 587.33, 783.99],
    };
    // A soft attack avoids speaker clicks. A quiet second harmonic adds the arcade color.
    (0..(notes.len() * 3600 + 6000))
        .map(|sample| {
            notes
                .iter()
                .enumerate()
                .map(|(index, hz)| {
                    let time = sample.saturating_sub(index * 3600) as f32 / 48000.;
                    let phase = time * hz * TAU;
                    let envelope = (time * 200.).min(1.) * (-33. * time).exp();
                    0.045 * envelope * (phase.sin() + 0.18 * (2. * phase).sin())
                })
                .sum()
        })
        .collect()
}

#[derive(Default)]
pub enum Sound {
    #[default]
    Off,
    Missing,
    On(Box<MixerDeviceSink>, Option<Arc<AtomicBool>>),
}
impl Sound {
    pub fn status(&self) -> &'static str {
        match self {
            Self::Off => "MUTE",
            Self::On(..) => "SOUND",
            Self::Missing => "NO AUDIO",
        }
    }

    pub fn set(&mut self, muted: bool) {
        *self = if muted {
            Self::Off
        } else {
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut out) => {
                    out.log_on_drop(false);
                    Self::On(Box::new(out), None)
                }
                Err(_) => Self::Missing,
            }
        };
    }
    /// Reconcile playback on redraw. A resize or theme change must not start
    /// a second copy. When leaving the menu, let the audio thread fade its
    /// own source over 1/12 second without blocking keyboard input.
    pub fn menu(&mut self, active: bool) {
        let Self::On(device, playing) = self else {
            return;
        };
        match (active, playing.as_ref()) {
            (true, None) => {
                let flag = Arc::new(AtomicBool::new(true));
                device.mixer().add(Score::new(Arc::clone(&flag)));
                *playing = Some(flag);
            }
            (false, Some(flag)) => {
                flag.store(false, Ordering::Relaxed);
                *playing = None;
            }
            (true, Some(_)) | (false, None) => {}
        }
    }

    pub fn play(&self, cue: Cue) {
        if let Self::On(out, _) = self {
            out.mixer().add(SamplesBuffer::new(
                NonZero::new(1).unwrap(),
                NonZero::new(48000).unwrap(),
                chime(cue),
            ));
        }
    }
}

impl Source for Score {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(1).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(score::RATE as u32).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues_are_quiet_bounded_and_distinct() {
        for cue in [Cue::Tap, Cue::Lock, Cue::Miss, Cue::Win] {
            let samples = chime(cue);
            assert!(samples.iter().all(|s| s.abs() < 0.1));
            assert!(samples.iter().any(|s| s.abs() > 0.01));
            assert!(samples.last().unwrap().abs() < 0.001);
        }
        assert_ne!(chime(Cue::Miss), chime(Cue::Win));
    }
}

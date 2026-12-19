//! One device mixes a streaming score and short action cues. Muted sessions
//! never open a device, and a missing output must not interrupt a turn.
mod level;
mod music;
mod score;
use level::{Voice::*, phrase};
use music::{Control, Stream};
pub use music::{Music, Track};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, buffer::SamplesBuffer};
use std::{
    f32::consts::TAU,
    num::NonZero,
    sync::{Arc, atomic::Ordering},
};

pub const STAR_MS: usize = 165;
pub const DELIVERY_MS: usize = 380;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    Tap,
    Lock,
    Miss,
    Win,
    Swap,
    Undo,
    Commit,
    Stars { count: u8, complete: bool },
}

/// Match the visual star cadence, then resolve the campaign with a short
/// answer to the title. No UI action waits for the notes to finish.
fn stars(count: u8, complete: bool) -> Vec<f32> {
    let mut notes = Vec::new();
    for (i, pitch) in [67, 71, 74].into_iter().take(count.into()).enumerate() {
        notes.push((i * STAR_MS, pitch, Bell, 1.55));
    }
    if complete {
        let start = usize::from(count) * STAR_MS + 75;
        for (t, pitch) in [
            (0, 76),
            (160, 72),
            (320, 74),
            (640, 67),
            (800, 71),
            (960, 72),
        ] {
            notes.push((start + t, pitch, Mallet, 1.95));
        }
        notes.push((start + 960, 60, Bell, 0.82));
    }
    phrase(&notes)
}

fn chime(cue: Cue) -> Vec<f32> {
    let notes: &[f32] = match cue {
        Cue::Swap => return phrase(&[(0, 72, Flip, 0.88), (84, 67, Flip, 0.88)]),
        Cue::Undo => return phrase(&[(0, 67, Flip, 0.88), (84, 72, Flip, 0.88)]),
        Cue::Commit => return phrase(&[(0, 55, Stamp, 1.27), (86, 62, Bell, 1.03)]),
        Cue::Stars { count, complete } => return stars(count, complete),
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

fn delivered(cue: Cue) -> Vec<f32> {
    let mut audio = phrase(&[(0, 60, Bell, 1.09), (95, 67, Bell, 0.98)]);
    let offset = DELIVERY_MS * score::RATE / 1000;
    let end = chime(cue);
    audio.resize(audio.len().max(offset + end.len()), 0.);
    for (a, b) in audio[offset..].iter_mut().zip(end) {
        *a += b;
    }
    audio
}

pub struct Player {
    device: MixerDeviceSink,
    current: Option<(Track, Arc<Control>)>,
}

#[derive(Default)]
pub enum Sound {
    #[default]
    Off,
    Missing,
    On(Box<Player>),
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
            // Some Bluetooth outputs reject Rodio's fixed buffer. Retry with
            // Core Audio's buffer on the selected device before giving up.
            #[cfg(target_os = "macos")]
            let sink = DeviceSinkBuilder::from_default_device()
                .and_then(|builder| builder.open_sink_or_fallback());
            #[cfg(not(target_os = "macos"))]
            let sink = DeviceSinkBuilder::open_default_sink();
            match sink {
                Ok(mut out) => {
                    out.log_on_drop(false);
                    Self::On(Box::new(Player {
                        device: out,
                        current: None,
                    }))
                }
                Err(_) => Self::Missing,
            }
        };
    }
    /// Reconcile on redraw. A selection, resize or theme change must
    /// never restart a track. The old source fades on its own sample clock.
    pub fn track(&mut self, track: Option<Track>) {
        let Self::On(player) = self else { return };
        if player.current.as_ref().map(|(id, _)| *id) == track {
            return;
        }
        if let Some((_, control)) = player.current.take() {
            control.stop.store(true, Ordering::Relaxed);
        }
        if let Some(track) = track {
            let control = Arc::new(Control::default());
            player
                .device
                .mixer()
                .add(Stream::new(track, control.clone()));
            player.current = Some((track, control));
        }
    }

    pub fn play(&self, cue: Cue) {
        self.mix(|| chime(cue));
    }

    pub fn delivery(&self, cue: Cue) {
        self.mix(|| delivered(cue));
    }

    fn mix(&self, render: impl FnOnce() -> Vec<f32>) {
        if let Self::On(player) = self {
            if let Some((track, control)) = &player.current
                && *track != Track::Menu
            {
                control.duck.store(true, Ordering::Relaxed);
            }
            player.device.mixer().add(SamplesBuffer::new(
                NonZero::new(1).unwrap(),
                NonZero::new(score::RATE as u32).unwrap(),
                render(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues_are_quiet_bounded_and_distinct() {
        for cue in [
            Cue::Tap,
            Cue::Lock,
            Cue::Miss,
            Cue::Win,
            Cue::Swap,
            Cue::Undo,
            Cue::Commit,
            Cue::Stars {
                count: 3,
                complete: true,
            },
        ] {
            let samples = chime(cue);
            assert!(samples.iter().all(|s| s.abs() < 0.1));
            assert!(samples.iter().any(|s| s.abs() > 0.01));
            assert!(samples.last().unwrap().abs() < 0.001);
        }
        assert_ne!(chime(Cue::Miss), chime(Cue::Win));
    }

    #[test]
    fn swap_delivery_and_completion_have_distinct_cues() {
        assert_ne!(chime(Cue::Swap), chime(Cue::Undo));
        let win = Cue::Stars {
            count: 1,
            complete: false,
        };
        let one = chime(win);
        let three = chime(Cue::Stars {
            count: 3,
            complete: false,
        });
        let step = score::RATE * STAR_MS / 1000;
        assert_eq!(one[..step], three[..step]);
        assert_ne!(one[step..2 * step], three[step..2 * step]);
        let finale = chime(Cue::Stars {
            count: 3,
            complete: true,
        });
        assert!(finale.len() > three.len());
        let bridge = delivered(win);
        let offset = score::RATE * DELIVERY_MS / 1000;
        assert_eq!(bridge.len(), offset + one.len());
        assert_eq!(bridge[..offset], delivered(Cue::Miss)[..offset]);
        assert!(bridge.iter().all(|x| x.abs() < 0.1));
    }
}

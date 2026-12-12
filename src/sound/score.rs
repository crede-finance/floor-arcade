//! An eight-bar menu loop in C major, 96 BPM. Each step is an eighth note.
use std::{
    f32::consts::TAU,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) const RATE: usize = 48_000;
const STEP: usize = RATE * 60 / 96 / 2;
const BAR: usize = STEP * 8;
const RELEASE: usize = RATE / 12;

struct Bar {
    bass: [u8; 2],
    chord: [u8; 4],
    tune: [u8; 8],
}

// MIDI pitches, with zero for a rest. Leave space at the end of each answer.
const SONG: [Bar; 8] = [
    Bar {
        bass: [41, 48],
        chord: [57, 60, 64, 67],
        tune: [76, 0, 72, 74, 0, 76, 79, 0],
    },
    Bar {
        bass: [43, 50],
        chord: [55, 59, 62, 69],
        tune: [74, 0, 0, 71, 0, 69, 67, 0],
    },
    Bar {
        bass: [40, 47],
        chord: [55, 59, 62, 64],
        tune: [71, 0, 67, 71, 0, 74, 76, 0],
    },
    Bar {
        bass: [45, 52],
        chord: [57, 60, 64, 71],
        tune: [72, 0, 0, 0, 0, 67, 69, 72],
    },
    Bar {
        bass: [41, 48],
        chord: [57, 60, 64, 67],
        tune: [76, 0, 72, 74, 0, 76, 79, 81],
    },
    Bar {
        bass: [43, 50],
        chord: [55, 59, 62, 69],
        tune: [79, 0, 74, 0, 71, 0, 67, 0],
    },
    Bar {
        bass: [38, 45],
        chord: [53, 57, 60, 64],
        tune: [69, 0, 72, 76, 0, 74, 72, 0],
    },
    Bar {
        bass: [36, 43],
        chord: [55, 60, 64, 69],
        tune: [67, 0, 0, 0, 0, 0, 72, 74],
    },
];

pub(super) struct Score {
    frame: usize,
    tail: usize,
    playing: Arc<AtomicBool>,
    frequencies: [f32; 128],
}

impl Score {
    pub(super) fn new(playing: Arc<AtomicBool>) -> Self {
        Self {
            frame: 0,
            tail: RELEASE,
            playing,
            frequencies: std::array::from_fn(|m| 440. * 2f32.powf((m as f32 - 69.) / 12.)),
        }
    }

    fn note(&self, pitch: u8, age: usize, length: usize, voice: Voice) -> f32 {
        if pitch == 0 {
            return 0.;
        }
        let t = age as f32 / RATE as f32;
        let phase = self.frequencies[pitch as usize] * t * TAU;
        let body = phase.sin();
        let (wave, gain, decay) = match voice {
            // A band-limited pulse and triangle keep the chip timbre soft at high notes.
            Voice::Lead => (
                body + 0.22 * (phase * 3.).sin() + 0.08 * (phase * 5.).sin(),
                0.037,
                6.0,
            ),
            Voice::Keys => (body + 0.15 * (phase * 2.).sin(), 0.015, 8.0),
            Voice::Bass => (body - 0.11 * (phase * 3.).sin(), 0.032, 2.4),
        };
        let attack = (t * 140.).min(1.);
        let release = ((length - age) as f32 / 1500.).min(1.);
        wave * gain * attack * release * (-decay * t).exp()
    }

    fn melody(&self, frame: usize) -> f32 {
        let bar = &SONG[frame / BAR];
        let step = frame % BAR / STEP;
        let duration = if step < 7 && bar.tune[step + 1] == 0 {
            2 * STEP
        } else {
            STEP
        };
        let age = frame % STEP;
        if bar.tune[step] == 0 && step > 0 {
            self.note(bar.tune[step - 1], age + STEP, 2 * STEP, Voice::Lead)
        } else {
            self.note(bar.tune[step], age, duration, Voice::Lead)
        }
    }
}

enum Voice {
    Lead,
    Keys,
    Bass,
}

impl Iterator for Score {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if !self.playing.load(Ordering::Relaxed) {
            self.tail = self.tail.checked_sub(1)?;
        }
        let total = SONG.len() * BAR;
        let i = self.frame;
        let bar = &SONG[i / BAR];
        let step = i % BAR / STEP;
        let arpeggio = [0, 2, 1, 3, 2, 1, 3, 1];
        let bass = self.note(bar.bass[step / 4], i % (4 * STEP), 4 * STEP, Voice::Bass);
        let keys = self.note(bar.chord[arpeggio[step]], i % STEP, STEP, Voice::Keys);
        let echo = self.melody((i + total - STEP * 3 / 2) % total);
        self.frame = (i + 1) % total;
        Some((bass + keys + self.melody(i) + echo * 0.17) * self.tail as f32 / RELEASE as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loop_repeats_cleanly_and_stops_with_a_short_fade() {
        let playing = Arc::new(AtomicBool::new(true));
        let mut score = Score::new(playing.clone());
        let samples: Vec<_> = score.by_ref().take(BAR * SONG.len()).collect();
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 0.12));
        assert!(samples.iter().any(|s| s.abs() > 0.03));
        assert!(samples.windows(2).all(|s| (s[0] - s[1]).abs() < 0.02));
        assert_eq!(
            &samples[..1000],
            score.by_ref().take(1000).collect::<Vec<_>>()
        );
        playing.store(false, Ordering::Relaxed);
        let fade: Vec<_> = score.take(RELEASE + 1).collect();
        assert_eq!(fade.len(), RELEASE);
        assert_eq!(fade.last(), Some(&0.));
    }
}

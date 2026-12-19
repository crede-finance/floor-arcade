//! An eight-bar menu loop in C major, 96 BPM. Each step is an eighth note.
use std::f32::consts::TAU;

pub(super) const RATE: usize = 48_000;
pub(super) const STEP: usize = RATE * 60 / 96 / 2;
pub(super) const BAR: usize = STEP * 8;
const ECHO: usize = STEP * 3 / 2;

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

pub(super) fn harmony(index: usize) -> (u8, [u8; 4]) {
    (SONG[index].bass[0], SONG[index].chord)
}

pub(super) struct Score {
    frame: usize,
    frequencies: [f32; 128],
    delay: Vec<f32>,
}

impl Score {
    pub(super) fn new() -> Self {
        Self {
            frame: 0,
            frequencies: std::array::from_fn(|m| 440. * 2f32.powf((m as f32 - 69.) / 12.)),
            delay: vec![0.; ECHO],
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

    fn echo(&self) -> f32 {
        // The intro echoes the previous loop's final notes. Once the delay
        // is full, reuse the exact melody samples we have already played.
        if self.frame < ECHO {
            self.melody(SONG.len() * BAR + self.frame - ECHO)
        } else {
            self.delay[self.frame % ECHO]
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
        let total = SONG.len() * BAR;
        let i = self.frame;
        let bar = &SONG[i / BAR];
        let step = i % BAR / STEP;
        let arpeggio = [0, 2, 1, 3, 2, 1, 3, 1];
        let bass = self.note(bar.bass[step / 4], i % (4 * STEP), 4 * STEP, Voice::Bass);
        let keys = self.note(bar.chord[arpeggio[step]], i % STEP, STEP, Voice::Keys);
        let echo = self.echo();
        let melody = self.melody(i);
        self.delay[i % ECHO] = melody;
        self.frame = (i + 1) % total;
        Some(bass + keys + melody + echo * 0.17)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delayed_melody_matches_the_circular_score_across_the_loop() {
        let mut score = Score::new();
        let total = SONG.len() * BAR;
        for i in 0..total + 2 * ECHO {
            let expected = score.melody((i + total - ECHO) % total);
            assert_eq!(score.echo().to_bits(), expected.to_bits(), "frame {i}");
            score.next().unwrap();
        }
    }

    #[test]
    fn menu_loop_repeats_cleanly() {
        let mut score = Score::new();
        let samples: Vec<_> = score.by_ref().take(BAR * SONG.len()).collect();
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 0.12));
        assert!(samples.iter().any(|s| s.abs() > 0.03));
        assert!(samples.windows(2).all(|s| (s[0] - s[1]).abs() < 0.02));
        assert_eq!(
            &samples[..1000],
            score.by_ref().take(1000).collect::<Vec<_>>()
        );
    }
}

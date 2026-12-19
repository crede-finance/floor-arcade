//! Two quiet 32-bar arrangements of the title at 96 BPM. Mix short blocks
//! in score order, reusing frequent notes without allocating during playback.
use super::score::{BAR, RATE, STEP, harmony};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};

const LENGTH: usize = 32 * BAR;
const MS: usize = RATE / 1000;
const BLOCK: usize = 128;

#[derive(Clone, Copy)]
pub(super) enum Voice {
    Root,
    Bass,
    Pad,
    Key,
    Lead,
    Mallet,
    Flip,
    Stamp,
    Bell,
}

use Voice::*;

struct Note {
    start: usize,
    length: usize,
    attack: f32,
    decay: f32,
    gain: f32,
    phase_step: f32,
    voice: Voice,
    cache: Option<usize>,
}

impl Note {
    fn new(start: usize, pitch: u8, voice: Voice, volume: f32) -> Self {
        // Duration and attack in milliseconds, decay per second.
        let (duration, attack, decay, gain) = match voice {
            Root => (2430, 30, 1.42, 0.010),
            Bass => (1710, 21, 1.85, 0.011),
            Pad => (2620, 210, 0.51, 0.0034),
            Key => (1350, 16, 3.8, 0.0076),
            Lead => (1490, 13, 3.3, 0.0089),
            Mallet => (910, 9, 5.2, 0.009),
            Flip => (350, 5, 15., 0.023),
            Stamp => (300, 4, 19., 0.028),
            Bell => (660, 7, 8.8, 0.017),
        };
        let hz = 440. * 2f32.powf((pitch as f32 - 69.) / 12.);
        Self {
            start,
            length: duration * MS,
            attack: (attack * MS) as f32,
            decay,
            gain: volume * gain,
            phase_step: hz * TAU / RATE as f32,
            voice,
            cache: None,
        }
    }

    fn end(&self) -> usize {
        self.start + self.length
    }

    fn sample(&self, offset: usize) -> f32 {
        let age = offset as f32;
        let t = age / RATE as f32;
        let p = age * self.phase_step;
        let body = p.sin();
        let wave = match self.voice {
            Pad => 0.54 * body + 0.46 * (1.0016 * p).sin() + 0.06 * (2. * p).sin(),
            Root | Bass | Stamp => body - 0.11 * (3. * p).sin(),
            Lead | Flip => body + 0.17 * (3. * p).sin() + 0.052 * (5. * p).sin(),
            Mallet | Bell => {
                body + 0.23 * (2. * p).sin() * (-5. * t).exp()
                    + 0.09 * (3. * p).sin() * (-6. * t).exp()
            }
            Key => body + 0.15 * (2. * p).sin(),
        };
        let release = (self.length as f32 * 0.32).min((140 * MS) as f32);
        let edge = (age / self.attack).min((self.length - offset) as f32 / release);
        let envelope = if edge < 1. {
            (FRAC_PI_2 * edge).sin().powi(2)
        } else {
            1.
        };
        wave * self.gain * envelope * (-self.decay * t).exp()
    }
}

/// Short, triggered effects share the level instruments.
pub(super) fn phrase(notes: &[(usize, u8, Voice, f32)]) -> Vec<f32> {
    let mut out = Vec::new();
    for &(ms, pitch, voice, volume) in notes {
        let note = Note::new(ms * MS, pitch, voice, volume);
        out.resize(out.len().max(note.end()), 0.);
        for (i, sample) in out[note.start..note.end()].iter_mut().enumerate() {
            *sample += note.sample(i);
        }
    }
    out
}

// Voice determines the envelope and duration. Keep the exact pitch and
// gain bits so a quiet echo never borrows the louder original's samples.
fn note_cache(notes: &mut [Note]) -> Vec<Vec<f32>> {
    let mut groups = BTreeMap::new();
    for (i, note) in notes.iter().enumerate() {
        let key = (
            note.voice as u8,
            note.phase_step.to_bits(),
            note.gain.to_bits(),
        );
        groups.entry(key).or_insert_with(Vec::new).push(i);
    }

    // At five plays we skip at least four renders per entry and keep each
    // current score under 8 MiB. Reserve here, synthesize on first play.
    let mut cache = Vec::new();
    for group in groups.into_values().filter(|group| group.len() >= 5) {
        let slot = cache.len();
        cache.push(Vec::with_capacity(notes[group[0]].length));
        for i in group {
            notes[i].cache = Some(slot);
        }
    }
    cache
}

pub(super) struct Level {
    notes: Vec<Note>,
    cache: Vec<Vec<f32>>,
    block: [f32; BLOCK],
    frame: usize,
    first: usize,
    next: usize,
    volume: f32,
}

impl Level {
    pub(super) fn new(wick: bool) -> Self {
        let mut notes = Vec::new();
        let mut add = |start, pitch, voice, gain| {
            notes.push(Note::new(start, pitch, voice, gain));
            if matches!(voice, Key | Lead | Mallet) {
                notes.push(Note::new(start + STEP * 3 / 2, pitch, voice, gain * 0.16));
                notes.push(Note::new(start + STEP * 3, pitch, voice, gain * 0.042));
            }
        };
        // Begin on G, answering the menu's opening F. Later phrases change
        // voicing and density, leaving a rest before each return.
        for section in 0..4 {
            for (bar, chord) in [1, 2, 3, 4, 5, 6, 7, 7].into_iter().enumerate() {
                let (root, keys) = harmony(chord);
                let at = (section * 8 + bar) * BAR;
                let mut play = |offset, pitch, voice, gain| {
                    add(at + offset, pitch, voice, gain);
                };
                if bar == 7 {
                    play(0, 43, Bass, 0.47);
                    play(STEP, 64, Key, 0.52);
                    continue;
                }
                let sparse = section == 2;
                if wick {
                    play(0, root, Root, 1.);
                    for (n, &pitch) in keys[1..].iter().enumerate() {
                        play(n * 26 * MS, pitch, Pad, 0.74);
                    }
                    play(0, keys[0], Key, 0.92);
                    if !sparse {
                        play(2 * STEP, keys[2], Key, 0.81);
                        play(5 * STEP, keys[1], Key, 0.62);
                    }
                } else {
                    play(0, root, Bass, 1.14);
                    if bar.is_multiple_of(2) && bar < 6 && !sparse {
                        play(4 * STEP, root + 7, Bass, 0.63);
                    }
                    for (n, &pitch) in keys[..3].iter().enumerate() {
                        play(n * 52 * MS, pitch, Pad, 0.62);
                    }
                    play(STEP, keys[0], Mallet, 0.97);
                    if !sparse {
                        play(3 * STEP, keys[1], Mallet, 0.84);
                        if bar.is_multiple_of(2) {
                            play(6 * STEP, keys[2], Mallet, 0.52);
                        }
                    }
                }
            }
            // (bar, eighth, MIDI note, gain) for each game's call and answer.
            let line: &[(usize, usize, u8, f32)] = match (wick, section) {
                (true, 0) => &[
                    (0, 4, 74, 0.86),
                    (0, 7, 71, 0.70),
                    (1, 4, 67, 0.85),
                    (2, 3, 72, 0.72),
                    (2, 6, 69, 0.65),
                    (4, 2, 71, 0.83),
                    (4, 5, 69, 0.64),
                    (5, 0, 65, 0.66),
                    (6, 0, 67, 0.74),
                ],
                (false, 0) => &[
                    (0, 5, 62, 0.91),
                    (0, 6, 67, 0.71),
                    (1, 4, 64, 0.77),
                    (2, 4, 69, 0.74),
                    (3, 1, 67, 0.73),
                    (3, 5, 64, 0.70),
                    (4, 3, 62, 0.92),
                    (5, 5, 65, 0.78),
                    (6, 0, 60, 0.93),
                ],
                (true, 1) => &[
                    (0, 3, 71, 0.74),
                    (1, 1, 74, 0.62),
                    (1, 4, 76, 0.61),
                    (3, 2, 72, 0.77),
                    (4, 1, 69, 0.60),
                    (6, 0, 64, 0.67),
                ],
                (false, 1) => &[
                    (0, 2, 67, 0.81),
                    (1, 5, 62, 0.69),
                    (2, 2, 64, 0.74),
                    (4, 1, 59, 0.88),
                    (5, 3, 60, 0.67),
                    (6, 2, 64, 0.79),
                ],
                (true, 2) => &[(1, 3, 67, 0.60), (3, 2, 69, 0.68), (5, 4, 65, 0.55)],
                (false, 2) => &[(0, 4, 59, 0.70), (2, 3, 60, 0.65), (5, 2, 62, 0.69)],
                (true, _) => &[
                    (0, 4, 74, 0.79),
                    (1, 0, 71, 0.74),
                    (2, 5, 69, 0.58),
                    (3, 3, 72, 0.69),
                    (4, 4, 71, 0.68),
                    (5, 3, 69, 0.64),
                    (6, 1, 67, 0.75),
                ],
                (false, _) => &[
                    (0, 4, 62, 0.84),
                    (1, 1, 64, 0.74),
                    (2, 1, 69, 0.67),
                    (3, 1, 65, 0.68),
                    (4, 0, 67, 0.77),
                    (5, 2, 64, 0.79),
                    (6, 1, 60, 0.88),
                ],
            };
            for &(bar, step, pitch, volume) in line {
                let start = (section * 8 + bar) * BAR + step * STEP;
                let voice = if wick { Lead } else { Key };
                add(start, pitch, voice, volume);
            }
        }
        notes.sort_by_key(|n| n.start);
        Self {
            cache: note_cache(&mut notes),
            block: [0.; BLOCK],
            notes,
            frame: 0,
            first: 0,
            next: 0,
            // Match both opening phrases to 11 dB below the menu.
            volume: if wick { 1.19946 } else { 1.11557 },
        }
    }

    fn render_block(&mut self) {
        let start = self.frame;
        let end = (start + BLOCK).min(LENGTH);
        while self.next < self.notes.len() && self.notes[self.next].start < end {
            self.next += 1;
        }
        while self.first < self.next && self.notes[self.first].end() <= start {
            self.first += 1;
        }
        self.block.fill(0.);
        for note in &self.notes[self.first..self.next] {
            let from = note.start.max(start);
            let to = note.end().min(end);
            if from >= to {
                continue;
            }
            let output = &mut self.block[from - start..to - start];
            let ages = from - note.start..to - note.start;
            if let Some(slot) = note.cache {
                let samples = &mut self.cache[slot];
                while samples.len() < ages.end {
                    samples.push(note.sample(samples.len()));
                }
                for (dst, sample) in output.iter_mut().zip(&samples[ages]) {
                    *dst += sample;
                }
            } else {
                for (dst, age) in output.iter_mut().zip(ages) {
                    *dst += note.sample(age);
                }
            }
        }
    }
}

impl Iterator for Level {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let slot = self.frame % BLOCK;
        if slot == 0 {
            self.render_block();
        }
        let sample = self.block[slot];
        self.frame += 1;
        if self.frame == LENGTH {
            self.frame = 0;
            self.first = 0;
            self.next = 0;
        }
        Some(sample * self.volume)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::score::Score;

    fn rms(samples: impl Iterator<Item = f32>, count: usize) -> f32 {
        (samples.take(count).map(|s| s * s).sum::<f32>() / count as f32).sqrt()
    }

    #[test]
    fn cached_blocks_match_a_direct_mix_of_every_note() {
        for wick in [true, false] {
            let mut score = Level::new(wick);
            let reserved: usize = score.cache.iter().map(Vec::capacity).sum();
            assert!(reserved > 0 && reserved * size_of::<f32>() < 8 * 1024 * 1024);

            let mut direct = vec![0.; LENGTH];
            for note in &score.notes {
                let span = &mut direct[note.start..note.end().min(LENGTH)];
                for (offset, sample) in span.iter_mut().enumerate() {
                    *sample += note.sample(offset);
                }
            }
            for (i, sample) in direct.into_iter().enumerate() {
                let expected = sample * score.volume;
                let actual = score.next().unwrap();
                assert_eq!(
                    actual.to_bits(),
                    expected.to_bits(),
                    "wick={wick}, frame {i}"
                );
            }
            assert_eq!(
                score.cache.iter().map(Vec::capacity).sum::<usize>(),
                reserved
            );
        }
    }

    #[test]
    fn the_two_distinct_level_scores_loop_quietly_without_a_click() {
        assert_eq!(LENGTH, 80 * RATE);
        let menu = rms(Score::new(), 8 * BAR);
        let mut openings = Vec::new();
        for wick in [true, false] {
            let mut score = Level::new(wick);
            let audio = score.by_ref().take(LENGTH).collect::<Vec<_>>();
            assert!(audio.iter().all(|n| n.is_finite() && n.abs() < 0.05));
            assert!(audio.windows(2).all(|p| (p[1] - p[0]).abs() < 0.005));
            assert!((audio[0] - audio[LENGTH - 1]).abs() < 0.0001);
            let db = 20. * (rms(audio.iter().copied(), LENGTH) / menu).log10();
            assert!((-15.0..-8.0).contains(&db), "{db} dB");
            let opening = audio[..RATE].to_vec();
            assert_eq!(opening, score.take(RATE).collect::<Vec<_>>());
            assert_ne!(audio[..8 * BAR], audio[8 * BAR..16 * BAR]);
            openings.push(opening);
        }
        assert_ne!(openings[0], openings[1]);
    }
}

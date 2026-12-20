//! Shared terminal animation, independent of the puzzle and audio clocks.
//! A score is final before its first star lights. No frame consumes input.
use crate::sound::{Cue, DELIVERY_MS, STAR_MS};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Award {
    pub stars: u8,
    pub record: bool,
    pub complete: bool,
    pub delivery: bool,
}

impl Award {
    pub fn cue(self) -> Cue {
        Cue::Stars {
            count: self.stars,
            complete: self.complete,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Scene {
    #[default]
    Quiet,
    Title,
    Result(Award),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lights {
    pub glint: Option<usize>,
    pub lit: u8,
    pub banner: &'static str,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            glint: None,
            lit: 3,
            banner: "",
        }
    }
}

impl Scene {
    /// Return a frame and the next change, in milliseconds since entry.
    fn at(self, elapsed: usize, still: bool) -> (Lights, Option<usize>) {
        let mut lights = Lights::default();
        match self {
            Self::Title if !still => {
                let cycle = elapsed / 20_000 * 20_000;
                let start = cycle + 12_000;
                if elapsed < start {
                    return (lights, Some(start));
                }
                let step = (elapsed - start) / 80;
                if step <= 24 {
                    lights.glint = Some(step);
                    return (lights, Some(start + (step + 1) * 80));
                }
                return (lights, Some(start + 20_000));
            }
            Self::Result(award) => {
                let start = if award.delivery { DELIVERY_MS } else { 0 };
                if !still && award.stars > 0 {
                    if elapsed < start {
                        lights.lit = 0;
                        return (lights, Some(start));
                    }
                    let n = 1 + (elapsed - start) / STAR_MS;
                    if n < usize::from(award.stars) {
                        lights.lit = n as u8;
                        return (lights, Some(start + n * STAR_MS));
                    }
                }
                let badge = start + usize::from(award.stars.saturating_sub(1)) * STAR_MS;
                if award.record {
                    match elapsed.saturating_sub(badge) {
                        _ if still => lights.banner = "NEW RECORD",
                        0..=239 => {
                            lights.banner = "NEW RECORD";
                            return (lights, Some(badge + 240));
                        }
                        240..=1839 => {
                            lights.banner = "* NEW RECORD *";
                            return (lights, Some(badge + 1840));
                        }
                        _ => {}
                    }
                }
                if award.complete {
                    lights.banner = "ALL CLEAR";
                }
            }
            _ => {}
        }
        (lights, None)
    }
}

/// Sleep until a visible change. Resizing preserves both timelines.
#[derive(Default)]
pub struct Animation {
    scene: Scene,
    start: Option<Instant>,
    pub next: Option<Instant>,
}

impl Animation {
    pub fn input(&mut self) {
        if self.scene == Scene::Title {
            self.start = None;
        }
    }

    pub fn frame(&mut self, scene: Scene, now: Instant, still: bool) -> Lights {
        if self.scene != scene {
            self.scene = scene;
            self.start = None;
        }
        let start = *self.start.get_or_insert(now);
        let (lights, next) = scene.at(now.duration_since(start).as_millis() as usize, still);
        self.next = next.map(|ms| start + Duration::from_millis(ms as u64));
        lights
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_uses_elapsed_time_and_never_steals_a_key() {
        let start = Instant::now();
        let mut clock = Animation::default();
        for ms in [0, 10_000, 11_999] {
            let frame = clock.frame(Scene::Title, start + Duration::from_millis(ms), false);
            assert_eq!(frame.glint, None);
            assert_eq!(clock.next, Some(start + Duration::from_secs(12)));
        }
        let now = start + Duration::from_millis(12_800);
        assert_eq!(clock.frame(Scene::Title, now, false).glint, Some(10));
        clock.input();
        assert_eq!(clock.frame(Scene::Title, now, false).glint, None);
        assert_eq!(clock.next, Some(now + Duration::from_secs(12)));
        assert_eq!(clock.frame(Scene::Quiet, now, false), Lights::default());
        assert_eq!(clock.next, None);
        assert_eq!(Scene::Title.at(32_800, false).0.glint, Some(10));
        assert_eq!(Scene::Title.at(32_800, true), (Lights::default(), None));
    }

    #[test]
    fn star_notes_and_record_hold_share_one_timeline() {
        let scene = Scene::Result(Award {
            stars: 3,
            record: true,
            complete: true,
            delivery: false,
        });
        assert_eq!(scene.at(0, false).0.lit, 1);
        assert_eq!(scene.at(STAR_MS, false).0.lit, 2);
        assert_eq!(scene.at(STAR_MS * 2 - 1, false).0.banner, "");
        assert_eq!(scene.at(STAR_MS * 2, false).0.banner, "NEW RECORD");
        assert_eq!(scene.at(700, false).0.banner, "* NEW RECORD *");
        assert_eq!(scene.at(2500, false).0.banner, "ALL CLEAR");
        assert_eq!(scene.at(2500, false).1, None);
        assert_eq!(scene.at(0, true).0.lit, 3);
        assert_eq!(scene.at(0, true).1, None);
        let delivered = Scene::Result(Award {
            stars: 1,
            delivery: true,
            ..Award::default()
        });
        assert_eq!(delivered.at(0, false).0.lit, 0);
        assert_eq!(delivered.at(0, false).1, Some(DELIVERY_MS));
        assert!(delivered.at(DELIVERY_MS, false).0.lit >= 1);
        assert!(delivered.at(0, true).0.lit >= 1);
    }
}

//! Terminal navigation and preferences. An overlay only changes what is
//! visible. Returning from a receipt or a hint must preserve the draft order.
use crate::{progress::Progress, sound::Cue, theme::Theme};
use floor_arcade::{
    PlayerRole,
    feedback::{Award, Lights, Scene},
    sound::{Music, Track},
};
use floor_engine::{Action, Board, Level, Phase, Puzzle, Receipt, Replay, Round, daily};
use std::borrow::Cow;
use time::Date;

pub const FLOOR: &str = "https://github.com/crede-finance/floor";
pub const ARCADE: &str = "https://github.com/crede-finance/floor-arcade";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Game,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Bill,
    Card,
    Quit,
}

pub use floor_arcade::terminal::Key;

pub enum Effect {
    None,
    Play(Cue),
    Print,
    Mute,
    Exit,
    Reveal,
    Delivery(Cue),
}

pub struct App {
    pub day: Date,
    pub page: Page,
    pub overlay: Option<Overlay>,
    pub round: Round,
    pub daily: bool,
    pub progress: Progress,
    pub muted: bool,
    pub theme: Option<Theme>,
    pub music: Music,
    pub award: Award,
    pub lights: Lights,
    pub warning: Option<String>,
    /// One-key feedback for controls with no visible row of their own.
    pub notice: Option<String>,
    pub reveal: Option<usize>,
    /// Browsing a day must never count as a pick, a hint or an attempt.
    pub inspect: Option<usize>,
    /// Input follows the layout last drawn. Resizing must never pick a day.
    pub wide_terminal: bool,
    /// Study controls belong to the overlay, independent of the draft cursor.
    pub bill_day: Option<usize>,
    pub scroll: usize,
}

impl App {
    pub fn new(day: Date, progress: Progress, mute: bool) -> Self {
        Self {
            day,
            page: Page::Home,
            overlay: None,
            round: Round::new(Level::Practice.board(0)),
            daily: false,
            muted: mute || progress.muted,
            music: progress.music,
            award: Award::default(),
            lights: Lights::default(),
            theme: Some(progress.theme),
            progress,
            warning: None,
            notice: None,
            reveal: None,
            inspect: None,
            wide_terminal: false,
            bill_day: None,
            scroll: 0,
        }
    }

    pub fn daily_board(&self) -> Board {
        daily(self.day.to_julian_day() as u32)
    }

    pub fn start(&mut self, level: Level, is_daily: bool) {
        self.page = Page::Game;
        self.notice = None;

        self.daily = is_daily;
        self.scroll = 0;
        self.reveal = None;
        self.inspect = None;
        self.bill_day = None;
        self.overlay = None;
        self.award = Award::default();
        self.round = Round::new(if is_daily {
            self.daily_board()
        } else {
            level.board(self.day.to_julian_day() as u32)
        });

        if let Some(key) = self.run_key()
            && let Some(&(attempts, hints)) = self.progress.runs.get(&key)
        {
            self.round.attempts = attempts;
            self.round.hints = hints;
        } else if is_daily && self.progress.daily.contains_key(&self.day.to_string()) {
            // Older saves recorded a solve without its attempt count.
            self.round.attempts = 1;
        }
    }

    pub fn displayed_role(&self) -> PlayerRole {
        self.round.board.level.role()
    }

    fn run_key(&self) -> Option<String> {
        if self.daily {
            Some(self.day.to_string())
        } else {
            self.round.board.level.number().map(|n| n.to_string())
        }
    }

    fn act(&mut self, action: Action) -> bool {
        if self.daily && action == Action::Retry && self.round.score().is_some() {
            self.start(self.round.board.level, true);
            return true;
        }
        if !self.round.act(action) {
            return false;
        }
        let Some(key) = self.run_key() else {
            return true;
        };
        let run = (self.round.restart_attempts(), self.round.hints);
        if run == (0, 0) || (!self.daily && self.round.score().is_some()) {
            self.progress.runs.remove(&key);
        } else {
            self.progress.runs.insert(key, run);
        }
        true
    }

    pub fn card(&self) -> String {
        let campaign = format!("{} / 36 stars", self.progress.total());
        let (title, run) = if self.page != Page::Game {
            (campaign, "floor-arcade".to_owned())
        } else {
            let level = self.round.board.level;
            let score = self.round.score().map_or_else(
                || campaign,
                |s| {
                    if s == 0 {
                        "practice".into()
                    } else {
                        format!("{s}/3 stars")
                    }
                },
            );
            let run = if self.daily {
                format!("floor-arcade daily --date {}", self.day)
            } else {
                format!("floor-arcade {}", level.slug())
            };
            let score = if self.daily {
                match &self.round.phase {
                    Phase::Result(_) if self.round.score().is_none() => {
                        "Daily challenge  /  Miss".into()
                    }
                    Phase::Result(_) => format!("Daily challenge  /  {score}"),
                    Phase::Arrange(_) | Phase::Choose(_) => "Daily challenge".into(),
                }
            } else {
                score
            };
            (format!("{}  /  {score}", level.title()), run)
        };
        format!("FLOOR ARCADE  //  WICK SHIFT\n{title}\nPlay   {run}\n{ARCADE}\nFloor  {FLOOR}")
    }

    fn record(&mut self) {
        self.award = Award::default();
        let Some(stars) = self.round.score() else {
            return;
        };
        if stars == 0 {
            self.progress.practiced = true;
        }
        let complete = self.progress.complete();
        let best = if self.daily {
            self.progress.daily.entry(self.day.to_string()).or_default()
        } else if let Some(n) = self.round.board.level.number() {
            &mut self.progress.campaign[n - 1]
        } else {
            return;
        };
        let record = stars > *best;
        *best = (*best).max(stars);
        self.award = Award {
            stars,
            record,
            complete: !complete && self.progress.complete(),
            delivery: false,
        };
    }

    pub fn track(&self) -> Option<Track> {
        if self.muted || self.overlay == Some(Overlay::Quit) {
            return None;
        }
        self.music.track(match self.page {
            Page::Home => Track::Menu,
            Page::Game => Track::WickShift,
        })
    }

    pub fn scene(&self) -> Scene {
        match self.page {
            Page::Home if self.overlay.is_none() => Scene::Title,
            Page::Game if self.reveal.is_none() && matches!(self.round.phase, Phase::Result(_)) => {
                Scene::Result(self.award)
            }
            _ => Scene::Quiet,
        }
    }

    pub fn input(&mut self, key: Key) -> Effect {
        use Key::*;
        self.notice = None;
        // Panels are views of the current plan. Moving between them must keep a pending day.
        if self.overlay != Some(Overlay::Quit) && matches!(key, Char('s')) {
            self.muted = !self.muted;
            self.progress.muted = self.muted;
            return Effect::Mute;
        }
        if self.overlay != Some(Overlay::Quit) {
            match key {
                Char('t') => {
                    self.progress.theme = self.theme.map_or(self.progress.theme, Theme::next);
                    self.theme = Some(self.progress.theme);
                    return Effect::None;
                }
                Char('j') => {
                    self.music = self.music.next();
                    self.progress.music = self.music;
                    return Effect::None;
                }
                _ => {}
            }
        }
        if let Some(dialog) = self.overlay {
            match (dialog, key) {
                (Overlay::Quit, Char('y' | 'q') | Enter) => return Effect::Exit,
                (Overlay::Quit, Char('n') | Escape) => self.overlay = None,
                (Overlay::Quit, _) => {}
                (_, Char('q')) => self.overlay = Some(Overlay::Quit),
                (Overlay::Help, Char('v')) if self.page == Page::Game => {
                    self.overlay = Some(Overlay::Bill);
                    self.scroll = 0;
                }
                (Overlay::Help | Overlay::Bill, Char('h'))
                    if self.page == Page::Game && self.round.score().is_none() =>
                {
                    self.scroll = 0;
                    return self.game_input(key);
                }
                (Overlay::Bill, Char('?')) => {
                    self.overlay = Some(Overlay::Help);
                    self.scroll = 0;
                }
                (Overlay::Help | Overlay::Bill, Char('b' | 'm' | 'p' | 'd' | 'c' | 'r')) => {
                    self.overlay = None;
                    self.scroll = 0;
                    return self.input(key);
                }
                (Overlay::Bill, Up | Down) if self.wide_terminal => {
                    self.move_bill_day(matches!(key, Down));
                }
                (_, Down) => self.scroll += 1,
                (_, Up) => self.scroll = self.scroll.saturating_sub(1),
                _ => {
                    self.overlay = None;
                    self.scroll = 0;
                }
            }
            return Effect::None;
        }
        self.bill_day = None;
        if !matches!(key, Char('1'..='7'))
            && self.reveal.take().is_some()
            && !matches!(key, Char('q' | 'c'))
        {
            return self.result_cue();
        }
        match key {
            Char('q') => self.overlay = Some(Overlay::Quit),
            Char('c') => {
                self.overlay = Some(Overlay::Card);
                self.scroll = 0;
                return Effect::Print;
            }
            Char('m') => self.page = Page::Home,
            Char('?') => {
                self.overlay = Some(Overlay::Help);
                self.scroll = 0;
            }
            _ => match self.page {
                Page::Home => {}
                Page::Game => return self.game_input(key),
            },
        }
        Effect::None
    }

    pub fn focused_day(&self, replay: &Replay) -> usize {
        self.inspect.unwrap_or_else(|| replay.critical_day())
    }

    /// The inspector and both desk layouts must agree on which days exist.
    /// A draft uses only staged swaps, never the partner under the cursor.
    /// Once the week is submitted the receipt owns those exact prices.
    pub fn bill_week(&self) -> Option<Cow<'_, Replay>> {
        match (&self.round.board.puzzle, &self.round.phase) {
            (Puzzle::Path(tape), Phase::Arrange(plan)) => {
                tape.play(plan.offer, &plan.swaps).map(Cow::Owned)
            }
            (_, Phase::Result(Receipt::Path { replay, .. })) => Some(Cow::Borrowed(replay)),
            _ => None,
        }
    }

    fn move_bill_day(&mut self, down: bool) {
        let Some(replay) = self.bill_week() else {
            return;
        };
        let count = replay.candles.len();
        let day = self.bill_day.unwrap_or_else(|| self.focused_day(&replay));
        self.bill_day = Some((day + if down { 1 } else { count - 1 }) % count);
    }

    fn game_input(&mut self, key: Key) -> Effect {
        use Key::*;
        let action = match key {
            Enter if self.round.score().is_some() => {
                self.page = Page::Home;
                return Effect::Play(Cue::Lock);
            }
            Enter => Action::Confirm,
            Char(n @ '1'..='7') => Action::Pick(n as usize - '1' as usize),
            Left | Right | Char(' ') => {
                let (Puzzle::Path(tape), Phase::Arrange(plan)) =
                    (&self.round.board.puzzle, &self.round.phase)
                else {
                    return Effect::None;
                };
                let preview = tape.play(plan.offer, &plan.swaps).expect("valid draft");
                let day = self.focused_day(&preview);
                let n = tape.cards.len();
                if matches!(key, Left | Right) {
                    let offset = if matches!(key, Left) { n - 1 } else { 1 };
                    self.inspect = Some((day + offset) % n);
                    return Effect::None;
                }
                Action::Pick(day)
            }
            Down if matches!(self.round.phase, Phase::Choose(_)) => Action::Cycle,
            Up if matches!(self.round.phase, Phase::Choose(_)) => Action::Previous,
            Char('k') => Action::Cycle,
            Char('r') => Action::Retry,
            Char('u') | Back => Action::Undo,
            Char('h') if self.round.score().is_some() => {
                self.overlay = Some(Overlay::Help);
                return Effect::None;
            }
            Char('h') => {
                self.overlay = None;
                Action::Hint
            }
            Char('v') => {
                self.overlay = Some(Overlay::Bill);
                self.scroll = 0;
                return Effect::None;
            }
            Escape => {
                self.page = Page::Home;
                return Effect::None;
            }
            Down => {
                self.scroll += 1;
                return Effect::None;
            }
            Up => {
                self.scroll = self.scroll.saturating_sub(1);
                return Effect::None;
            }
            _ => return Effect::None,
        };
        let submit =
            matches!(action, Action::Confirm) && !matches!(self.round.phase, Phase::Result(_));
        let swaps = |phase: &Phase| match phase {
            Phase::Arrange(plan) => Some(plan.swaps.len()),
            _ => None,
        };
        let before = swaps(&self.round.phase);
        if !self.act(action) {
            if let (Action::Confirm, Phase::Choose(i), Puzzle::Path(tape)) =
                (action, &self.round.phase, &self.round.board.puzzle)
            {
                self.notice = tape.offer_miss(tape.loans[*i]);
            } else if let (Phase::Arrange(plan), Puzzle::Path(tape)) =
                (&self.round.phase, &self.round.board.puzzle)
            {
                self.notice = match action {
                    Action::Confirm if plan.first.is_some() => {
                        Some("Pick a second day or press U to cancel the first pick.")
                    }
                    Action::Confirm => Some("Replay needs at least one complete swap."),
                    Action::Undo => Some("Nothing to undo. Pick a day first."),
                    Action::Pick(_) if !plan.can_pick(tape) => {
                        Some("Swap limit reached. Press U to change the last swap.")
                    }
                    Action::Pick(_) => Some("That day is outside this week."),
                    _ => None,
                }
                .map(String::from);
            }
            return Effect::None;
        }
        self.scroll = 0;
        self.reveal = None;
        match (&self.round.phase, action) {
            // Completing a pair and cancelling one both clear the first pick.
            // Follow only a newly staged swap, never a previous one.
            (Phase::Arrange(plan), Action::Pick(i))
                if self.wide_terminal && before.is_some_and(|n| n < plan.swaps.len()) =>
            {
                self.inspect = Some(i);
            }
            (Phase::Arrange(plan), Action::Pick(_) | Action::Undo) => self.inspect = plan.first,
            (_, Action::Retry | Action::Confirm) => self.inspect = None,
            _ => {}
        }
        if submit && let Phase::Result(receipt) = &self.round.phase {
            let path = matches!(receipt, Receipt::Path { .. });
            self.record();
            return if path {
                Effect::Reveal
            } else {
                self.result_cue()
            };
        }
        // The second pick and a committed undo have inverse motifs. A
        // cancelled first pick, cursor move or invalid pair cannot play one.
        if let (Some(old), Some(new)) = (before, swaps(&self.round.phase)) {
            if new > old {
                return Effect::Play(Cue::Swap);
            }
            if new < old && action == Action::Undo {
                return Effect::Play(Cue::Undo);
            }
        }
        Effect::Play(if action == Action::Confirm {
            Cue::Lock
        } else {
            Cue::Tap
        })
    }

    pub fn result_cue(&self) -> Effect {
        Effect::Play(match self.round.score() {
            Some(0) => Cue::Win,
            Some(_) => self.award.cue(),
            None => Cue::Miss,
        })
    }
}

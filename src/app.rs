//! Terminal navigation and preferences. An overlay only changes what is
//! visible. Returning from a receipt or a hint must preserve the draft order.
use crate::{progress::Progress, sound::Cue, theme::Theme};
use floor_engine::{
    Action, Board, LEVELS, Level, Phase, Puzzle, Receipt, Replay, Role, Round, daily,
};
use std::borrow::Cow;
use time::Date;

pub const FLOOR: &str = "https://github.com/crede-finance/floor";
pub const ARCADE: &str = "https://github.com/crede-finance/floor-arcade";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Boards(usize),
    Game,
    Complete,
}

/// The title preview and Enter must always refer to the same destination,
/// including after a saved campaign is complete.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuChoice {
    Practice,
    Continue(Level),
    Bounce,
    Boards,
    Daily,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Hint,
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
}

pub struct App {
    pub day: Date,
    pub page: Page,
    pub menu_index: usize,
    pub filter: Option<Role>,
    pub overlay: Option<Overlay>,
    pub round: Round,
    pub daily: bool,
    pub progress: Progress,
    pub muted: bool,
    pub theme: Option<Theme>,
    pub music: bool,
    pub warning: Option<String>,
    pub reveal: Option<usize>,
    /// Browsing a day must never count as a pick, a hint or an attempt.
    pub inspect: Option<usize>,
    /// Input follows the layout last drawn. Resizing must never pick a day.
    pub wide_terminal: bool,
    /// Study controls belong to the overlay, independent of the draft cursor.
    pub bill_day: Option<usize>,
    pub shallow_wick: bool,
    pub scroll: usize,
}

impl App {
    pub fn new(day: Date, progress: Progress, mute: bool) -> Self {
        Self {
            day,
            page: Page::Home,
            menu_index: 0,
            filter: None,
            overlay: None,
            round: Round::new(Level::Practice.board(0)),
            daily: false,
            muted: mute || progress.muted,
            music: progress.music != floor_arcade::sound::Music::Off,
            theme: Some(progress.theme),
            progress,
            warning: None,
            reveal: None,
            inspect: None,
            wide_terminal: false,
            bill_day: None,
            shallow_wick: false,
            scroll: 0,
        }
    }

    pub fn daily_board(&self) -> Board {
        daily(self.day.to_julian_day() as u32)
    }

    pub fn start(&mut self, level: Level, is_daily: bool) {
        self.page = Page::Game;
        self.filter = None;
        self.daily = is_daily;
        self.scroll = 0;
        self.reveal = None;
        self.inspect = None;
        self.bill_day = None;
        self.shallow_wick = false;
        self.overlay = None;
        self.round = Round::new(if is_daily {
            self.daily_board()
        } else {
            level.board(self.day.to_julian_day() as u32)
        });
    }

    pub fn card(&self) -> String {
        self.card_for(self.wide_terminal)
    }

    pub fn card_for(&self, wide: bool) -> String {
        let campaign = format!("{} / 36 stars", self.progress.total());
        let (title, run) = if self.page != Page::Game {
            (campaign, "wick-shift".to_owned())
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
                format!("wick-shift --daily --date {}", self.day)
            } else {
                level.number().map_or_else(
                    || "wick-shift --practice".into(),
                    |n| format!("wick-shift --board {n}"),
                )
            };
            let score = if wide && self.daily {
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
        if let Some(score) = self.round.score() {
            let best = if self.daily {
                self.progress.daily.entry(self.day.to_string()).or_default()
            } else if let Some(n) = self.round.board.level.number() {
                &mut self.progress.campaign[n - 1]
            } else {
                return;
            };
            *best = (*best).max(score);
        }
    }

    pub fn next_level(&self) -> Level {
        self.progress
            .campaign
            .iter()
            .position(|&s| s == 0)
            .map_or(LEVELS[0], |i| LEVELS[i])
    }

    pub fn menu_choice(&self) -> MenuChoice {
        match self.menu_index {
            1 => MenuChoice::Bounce,
            2 => MenuChoice::Boards,
            3 => MenuChoice::Daily,
            _ if self.progress.total() == 0 => MenuChoice::Practice,
            _ => MenuChoice::Continue(self.next_level()),
        }
    }

    fn advance(&mut self) {
        let current = self.round.board.level.number().unwrap_or_default();
        if self.daily {
            self.page = Page::Home;
        } else if self.progress.complete() {
            self.page = Page::Complete;
        } else {
            self.start(
                LEVELS
                    .get(current)
                    .copied()
                    .unwrap_or_else(|| self.next_level()),
                false,
            );
        }
    }

    fn move_cursor(&mut self, current: usize, direction: usize) {
        let i = (1..=LEVELS.len())
            .map(|n| (current + n * direction) % LEVELS.len())
            .find(|&i| self.filter.is_none_or(|role| LEVELS[i].role() == role))
            .unwrap_or(current);
        self.page = Page::Boards(i);
    }

    pub fn menu_music(&self) -> bool {
        self.page == Page::Home && self.music && !self.muted && self.overlay != Some(Overlay::Quit)
    }

    pub fn input(&mut self, key: Key) -> Effect {
        use Key::*;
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
                    self.music = !self.music;
                    self.progress.music = if self.music {
                        floor_arcade::sound::Music::All
                    } else {
                        floor_arcade::sound::Music::Off
                    };
                    return Effect::None;
                }
                _ => {}
            }
        }
        if let Some(dialog) = self.overlay {
            match (dialog, key) {
                (Overlay::Quit, Char('y' | 'q') | Enter) => return Effect::Exit,
                (Overlay::Hint, Char('h')) if self.round.hints < 3 => {
                    self.round.act(Action::Hint);
                }
                (Overlay::Quit, Char('n') | Escape) => self.overlay = None,
                (Overlay::Quit, _) => {}
                (_, Char('q')) => self.overlay = Some(Overlay::Quit),
                (Overlay::Help | Overlay::Hint, Char('v')) if self.page == Page::Game => {
                    self.overlay = Some(Overlay::Bill);
                    self.scroll = 0;
                }
                (Overlay::Help | Overlay::Bill, Char('h'))
                    if self.page == Page::Game && self.round.score().is_none() =>
                {
                    self.scroll = 0;
                    return self.game_input(key);
                }
                (Overlay::Hint | Overlay::Bill, Char('?')) => {
                    self.overlay = Some(Overlay::Help);
                    self.scroll = 0;
                }
                (
                    Overlay::Help | Overlay::Bill | Overlay::Hint,
                    Char('b' | 'm' | 'p' | 'd' | 'c' | 'r'),
                ) => {
                    self.overlay = None;
                    self.scroll = 0;
                    return self.input(key);
                }
                (Overlay::Bill, Up | Down) if self.wide_terminal => {
                    self.move_bill_day(matches!(key, Down));
                }
                (Overlay::Help, Up | Down) if self.wide_terminal => {
                    self.shallow_wick = !self.shallow_wick;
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
        self.shallow_wick = false;
        if self.reveal.take().is_some() && !matches!(key, Char('q' | 'c' | '1'..='7')) {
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
            Char('p') => self.start(Level::Practice, false),
            Char('d') => self.start(Level::Futures, true),
            Char('b') => {
                self.filter = None;
                self.page = Page::Boards(0);
                self.scroll = 0;
            }
            Char('?') => {
                self.overlay = Some(Overlay::Help);
                self.scroll = 0;
            }
            _ => match self.page {
                Page::Home => match key {
                    Up => self.menu_index = (self.menu_index + 3) % 4,
                    Down => self.menu_index = (self.menu_index + 1) % 4,
                    Enter => match self.menu_choice() {
                        MenuChoice::Practice => self.start(Level::Practice, false),
                        MenuChoice::Continue(level) => self.start(level, false),
                        MenuChoice::Bounce => self.start(Level::Bounce, false),
                        MenuChoice::Boards => return self.input(Char('b')),
                        MenuChoice::Daily => return self.input(Char('d')),
                    },
                    Char('1' | 'g') => self.start(LEVELS[0], false),
                    _ => {}
                },
                Page::Complete => self.page = Page::Home,
                Page::Boards(i) => match key {
                    Tab => {
                        self.filter = match self.filter {
                            None => Some(Role::Borrower),
                            Some(Role::Borrower) => Some(Role::Trader),
                            Some(Role::Trader) => Some(Role::Lender),
                            Some(Role::Lender | Role::Dealer) => None,
                        };
                        self.move_cursor(LEVELS.len() - 1, 1);
                    }
                    Up | Char('k') => self.move_cursor(i, LEVELS.len() - 1),
                    Down => self.move_cursor(i, 1),
                    Enter => self.start(LEVELS[i], false),
                    Char(n @ '1'..='9') => self.start(LEVELS[n as usize - '1' as usize], false),
                    Escape => self.page = Page::Home,
                    _ => {}
                },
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
                self.advance();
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
                self.overlay = Some(Overlay::Hint);
                Action::Hint
            }
            Char('v') => {
                self.overlay = Some(Overlay::Bill);
                self.scroll = 0;
                return Effect::None;
            }
            Escape => {
                self.page = Page::Boards(self.round.board.level.number().unwrap_or(1) - 1);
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
        self.scroll = 0;
        let draft = |phase: &Phase| match phase {
            Phase::Arrange(plan) => Some((plan.first, plan.swaps.len())),
            _ => None,
        };
        let before = draft(&self.round.phase);
        self.round.act(action);
        match (&self.round.phase, action) {
            // Confirming half a pair or pressing a number with no swaps
            // left has no effect on the plan or the day being inspected.
            (Phase::Arrange(_), Action::Pick(_) | Action::Confirm)
                if before == draft(&self.round.phase) => {}
            // Completing a pair and cancelling one both clear the first pick.
            // Follow only a newly staged swap, never a previous one.
            (Phase::Arrange(plan), Action::Pick(i))
                if self.wide_terminal && before.is_some_and(|(_, n)| n < plan.swaps.len()) =>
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
        Effect::Play(if action == Action::Confirm {
            Cue::Lock
        } else {
            Cue::Tap
        })
    }

    pub fn result_cue(&self) -> Effect {
        Effect::Play(if self.round.score().is_some() {
            Cue::Win
        } else {
            Cue::Miss
        })
    }
}

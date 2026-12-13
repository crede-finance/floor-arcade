//! Navigation and local preferences. A committed step is represented by
//! the engine value required to take the next step. Hints never submit.
use floor_arcade::{sound::Cue, terminal::Key, theme::Theme};
use floor_engine::{
    Money,
    last_bid::{Bid, Exit, Fills, LateRecovery, Position, Receipt, SHIFTS, Shift, practice::Route},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    // Required so an accidental --save pointing at Wick Shift fails closed.
    pub best_micros: [Option<i64>; SHIFTS.len()],
    pub theme: Theme,
    pub muted: bool,
    pub music_off: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Route(Route),
    Extra(Route, bool),
    Ticket(Route, bool),
    Bids { active: usize, bids: [Bid; 2] },
    Inventory(Fills, Exit),
    Late(Position, bool),
    Handoff,
    Result(Receipt),
}

impl Page {
    fn bids() -> Self {
        Self::Bids {
            active: 0,
            bids: [Bid::Pass; 2],
        }
    }

    pub fn practice(self) -> bool {
        matches!(self, Self::Route(..) | Self::Extra(..) | Self::Ticket(..))
    }

    pub fn hintable(self) -> bool {
        matches!(
            self,
            Self::Route(..)
                | Self::Extra(..)
                | Self::Bids { .. }
                | Self::Inventory(..)
                | Self::Late(..)
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Hint,
    Vault,
    Quit,
    Card,
}

pub enum Effect {
    None,
    Exit,
    Print,
    Play(Cue),
    Mute,
}

pub enum Turn {
    Solo,
    First,
    Second(Box<Receipt>),
}

pub struct App {
    pub profile: Profile,
    pub theme: Option<Theme>,
    pub music: bool,
    pub muted: bool,
    pub warning: Option<&'static str>,
    pub menu: usize,
    pub shift: Shift,
    pub turn: Turn,
    pub page: Page,
    pub overlay: Option<Overlay>,
    pub scroll: usize,
    pub hints: usize,
    pub inspect_first: bool,
}

fn select<T: Copy + PartialEq>(key: Key, choices: &[T], current: T) -> T {
    use Key::*;
    let i = choices.iter().position(|v| *v == current).unwrap_or(0);
    match key {
        Char(n @ '1'..='3') => choices
            .get(n as usize - '1' as usize)
            .copied()
            .unwrap_or(current),
        Up | Left => choices[(i + choices.len() - 1) % choices.len()],
        Down | Right | Tab | Char(' ') => choices[(i + 1) % choices.len()],
        _ => current,
    }
}

impl App {
    pub fn new(profile: Profile) -> Self {
        Self {
            theme: Some(profile.theme),
            music: !profile.music_off,
            muted: profile.muted,
            profile,
            warning: None,
            menu: 0,
            shift: SHIFTS[0],
            turn: Turn::Solo,
            page: Page::Home,
            overlay: None,
            scroll: 0,
            hints: 0,
            inspect_first: false,
        }
    }

    pub fn menu_music(&self) -> bool {
        self.music && self.page == Page::Home && !self.quitting()
    }
    pub fn quitting(&self) -> bool {
        self.overlay == Some(Overlay::Quit)
    }

    fn show(&mut self, page: Page) {
        self.page = page;
        self.overlay = None;
        self.hints = 0;
        self.scroll = 0;
        self.inspect_first = false;
    }

    pub fn practice(&mut self) {
        self.menu = 0;
        self.turn = Turn::Solo;
        self.show(Page::Route(Route::ViaHype));
    }

    pub fn start(&mut self, shift: Shift, duel: bool) {
        self.shift = shift;
        self.menu = shift.number();
        self.turn = if duel { Turn::First } else { Turn::Solo };
        self.show(Page::bids());
    }

    /// The first receipt is private through the entire second turn, even
    /// on the printed card or if the terminal is resized on the pass screen.
    pub fn first(&self) -> Option<Receipt> {
        match (&self.turn, self.page) {
            (Turn::Second(first), Page::Result(_)) => Some(**first),
            _ => None,
        }
    }

    pub fn inspected(&self) -> Option<Receipt> {
        if self.inspect_first {
            return self.first();
        }
        match self.page {
            Page::Result(r) => Some(r),
            _ => None,
        }
    }

    pub fn card(&self) -> String {
        let Page::Result(last) = self.page else {
            return String::new();
        };
        let mut lines = vec![format!(
            "FLOOR ARCADE / LAST BID / LB-{:02} (sim)",
            self.shift.number()
        )];
        for (i, r) in self.first().into_iter().chain([last]).enumerate() {
            let fills = r.position.fills();
            let [a, b] = fills.lots().map(|l| l.bid);
            lines.push(format!(
                "P{}  A {}  B {}  {}  C {}",
                i + 1,
                bid_name(a),
                bid_name(b),
                if fills.tokens() == 0 {
                    "No inventory"
                } else {
                    exit_name(r.position.exit())
                },
                if r.recovery == LateRecovery::Listed {
                    "pass"
                } else {
                    "buy"
                }
            ));
            lines.push(format!(
                "Selloff {}  Rally {}  Score {}",
                r.profit[0],
                r.profit[1],
                r.score()
            ));
        }
        lines.push(format!(
            "last-bid --shift {}{}",
            self.shift.number(),
            if self.first().is_some() {
                " --duel"
            } else {
                ""
            }
        ));
        lines.join("\n")
    }

    pub fn input(&mut self, key: Key) -> Effect {
        use Key::*;
        if self.quitting() {
            match key {
                Enter | Char('y' | 'q') => return Effect::Exit,
                Escape | Char('n') => self.overlay = None,
                _ => {}
            }
            return Effect::None;
        }
        match key {
            Char('q') => {
                self.overlay = Some(Overlay::Quit);
                self.scroll = 0;
                return Effect::None;
            }
            Char('t') => {
                self.profile.theme = self.theme.map_or(self.profile.theme, Theme::next);
                self.theme = Some(self.profile.theme);
                return Effect::None;
            }
            Char('s') => {
                self.muted = !self.muted;
                self.profile.muted = self.muted;
                return Effect::Mute;
            }
            Char('j') if self.page == Page::Home => {
                self.music = !self.music;
                self.profile.music_off = !self.music;
                return Effect::None;
            }
            _ => {}
        }
        if let Some(dialog) = self.overlay {
            match (dialog, key) {
                (Overlay::Hint, Char('h')) => self.hints = (self.hints + 1).min(3),
                (Overlay::Vault, Tab) if self.first().is_some() => {
                    self.inspect_first = !self.inspect_first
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
        match key {
            Char('?') => self.overlay = Some(Overlay::Help),
            Char('h') if self.page.hintable() => {
                self.hints = (self.hints + 1).min(3);
                self.overlay = Some(Overlay::Hint);
            }
            Char('v') if self.inspected().is_some() => self.overlay = Some(Overlay::Vault),
            Char('c') if self.inspected().is_some() => {
                self.overlay = Some(Overlay::Card);
                return Effect::Print;
            }
            Escape | Char('m') => {
                self.turn = Turn::Solo;
                self.show(Page::Home);
            }
            Char('p') if self.page == Page::Home => self.practice(),
            Char('d') if self.page == Page::Home => {
                self.start(SHIFTS[self.menu.saturating_sub(1)], true)
            }
            Char('d') if matches!(self.page, Page::Result(_)) => self.start(self.shift, true),
            Char('r') if self.page.practice() => self.practice(),
            Char('r') if matches!(self.page, Page::Result(_)) => {
                self.start(self.shift, !matches!(self.turn, Turn::Solo))
            }
            Char('r') if matches!(self.turn, Turn::Solo) && self.page.hintable() => {
                self.start(self.shift, false)
            }
            Tab if self.first().is_some() => self.inspect_first = !self.inspect_first,
            Enter => return self.confirm(),
            _ => {
                let before = self.page;
                self.change(key);
                if self.page != before || self.page == Page::Home {
                    return Effect::Play(Cue::Tap);
                }
            }
        }
        Effect::None
    }

    fn change(&mut self, key: Key) {
        use Key::*;
        match &mut self.page {
            Page::Home => match key {
                Up | Left => self.menu = (self.menu + SHIFTS.len()) % (SHIFTS.len() + 1),
                Down | Right | Tab => self.menu = (self.menu + 1) % (SHIFTS.len() + 1),
                Char(n @ '1'..='3') => self.start(SHIFTS[n as usize - '1' as usize], false),
                _ => {}
            },
            Page::Route(route) => *route = select(key, &[Route::ViaHype, Route::Split], *route),
            Page::Extra(_, buy) | Page::Late(_, buy) => *buy = select(key, &[false, true], *buy),
            Page::Bids { active, bids } => {
                if matches!(key, Up | Down | Tab) {
                    *active = 1 - *active;
                } else {
                    bids[*active] = select(key, &Bid::ALL, bids[*active]);
                }
            }
            Page::Inventory(fills, exit) if fills.tokens() > 0 => {
                *exit = select(key, &Exit::ALL, *exit)
            }
            _ => {}
        }
    }

    fn confirm(&mut self) -> Effect {
        match self.page {
            Page::Home if self.menu == 0 => self.practice(),
            Page::Home => self.start(SHIFTS[self.menu - 1], false),
            Page::Route(route) => self.show(Page::Extra(route, false)),
            Page::Extra(route, buy) => self.show(Page::Ticket(route, buy)),
            Page::Ticket(..) => self.start(SHIFTS[0], false),
            Page::Bids { bids, .. } => match self.shift.lock(bids) {
                Ok(fills) => self.show(Page::Inventory(fills, Exit::Local)),
                Err(_) => return Effect::Play(Cue::Miss),
            },
            Page::Inventory(fills, exit) => match fills.route(exit) {
                Some(position) => self.show(Page::Late(position, false)),
                None => return Effect::Play(Cue::Miss),
            },
            Page::Late(position, buy) => {
                let Ok(receipt) = position.finish(buy) else {
                    return Effect::Play(Cue::Miss);
                };
                let cue = match &self.turn {
                    Turn::First => {
                        self.turn = Turn::Second(Box::new(receipt));
                        self.show(Page::Handoff);
                        return Effect::Play(Cue::Lock);
                    }
                    Turn::Second(first) if first.score() == receipt.score() => Cue::Lock,
                    Turn::Second(_) => Cue::Win,
                    Turn::Solo => {
                        let best = &mut self.profile.best_micros[self.shift.number() - 1];
                        let score = receipt.score().micros();
                        *best = Some(best.map_or(score, |prior| prior.max(score)));
                        if receipt.cleared() {
                            Cue::Win
                        } else {
                            Cue::Miss
                        }
                    }
                };
                self.show(Page::Result(receipt));
                return Effect::Play(cue);
            }
            Page::Handoff => self.show(Page::bids()),
            Page::Result(receipt) => {
                if !matches!(self.turn, Turn::Solo)
                    || receipt.cleared() && self.shift.number() == SHIFTS.len()
                {
                    self.turn = Turn::Solo;
                    self.show(Page::Home);
                } else if receipt.cleared() {
                    self.start(SHIFTS[self.shift.number()], false);
                } else {
                    self.start(self.shift, false);
                }
            }
        }
        Effect::Play(Cue::Lock)
    }
}

pub fn bid_name(bid: Bid) -> &'static str {
    match bid {
        Bid::Pass => "Pass",
        Bid::Low => "95%",
        Bid::High => "97%",
    }
}
pub fn exit_name(exit: Exit) -> &'static str {
    match exit {
        Exit::Local => "Sell locally",
        Exit::Bridge => "Bridge",
        Exit::Hedged => "Bridge + short",
    }
}

pub fn best(profile: &Profile, shift: Shift) -> Option<Money> {
    profile.best_micros[shift.number() - 1].map(Money::from_micros)
}

//! Navigation and local preferences. A committed step is represented by
//! the engine value required to take the next step. Hints never submit.
use floor_arcade::{
    PlayerRole,
    feedback::{Award, Lights, Scene},
    sound::{Cue, Music, Track},
    terminal::Key,
    theme::Theme,
};
use floor_engine::last_bid::hypercore::{Desk, PREMIUM, Route as ExitRoute, Terms};
use floor_engine::{
    Money,
    last_bid::{Bid, Exit, Fills, LateRecovery, Position, Receipt, SHIFTS, Shift, practice::Route},
    usd,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    pub finished_hyper: bool,
    #[serde(default)]
    pub warmed_up: bool,
    pub best_micros: [Option<i64>; SHIFTS.len()],
    // Preserve scores for the earlier generator without comparing
    // different puzzles that happen to share a code.
    #[serde(
        default,
        rename = "markets",
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    old_markets: std::collections::BTreeMap<u16, [Option<i64>; SHIFTS.len()]>,
    #[serde(default, rename = "markets_v2")]
    pub markets: std::collections::BTreeMap<u16, [Option<i64>; SHIFTS.len()]>,
    pub theme: Theme,
    pub muted: bool,
    #[serde(default, alias = "music_off", deserialize_with = "Music::read")]
    pub music: Music,
}

impl Profile {
    pub fn cleared(&self, code: u16) -> usize {
        SHIFTS
            .into_iter()
            .filter(|&s| best(self, code, s).is_some_and(|n| n >= s.target()))
            .count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Setup(Terms),
    Dealer(Desk, Bid, ExitRoute),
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
        if let Self::Dealer(desk, ..) = self {
            return desk.lot().is_some();
        }
        matches!(
            self,
            Self::Setup(_)
                | Self::Route(..)
                | Self::Extra(..)
                | Self::Bids { .. }
                | Self::Inventory(..)
                | Self::Late(..)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Bill,
    Vault,
    Quit,
    Abandon,
    PassBoth,
    Card,
}

pub enum Effect {
    None,
    Exit,
    Print,
    Play(Cue),
    Delivery(Cue),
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
    pub music: Music,
    pub award: Award,
    pub lights: Lights,
    pub muted: bool,
    pub warning: Option<&'static str>,
    pub shift: Shift,
    pub code: u16,
    pub turn: Turn,
    pub page: Page,
    pub overlay: Option<Overlay>,
    pub scroll: usize,
    pub hints: usize,
    pub inspect_first: bool,
}

fn select<T: Copy + PartialEq>(key: Key, choices: &[T], current: T) -> T {
    select_enabled(key, choices, current, |_| true)
}

fn select_enabled<T: Copy + PartialEq>(
    key: Key,
    choices: &[T],
    current: T,
    enabled: impl Fn(T) -> bool,
) -> T {
    use Key::*;
    let Some(mut i) = choices.iter().position(|&choice| choice == current) else {
        return current;
    };
    let step = match key {
        Char(n @ '1'..='4') => {
            return choices
                .get(n as usize - '1' as usize)
                .copied()
                .filter(|&choice| enabled(choice))
                .unwrap_or(current);
        }
        Up | Left => choices.len() - 1,
        Down | Right | Tab | Char(' ') => 1,
        _ => return current,
    };
    for _ in choices {
        i = (i + step) % choices.len();
        if enabled(choices[i]) {
            return choices[i];
        }
    }
    current
}

/// Let the player plan an exit before choosing a bid. Passing itself
/// ignores the exit, so check it against a purchase they could fund.
pub fn exit_basis(desk: &Desk, bid: Bid) -> Option<Bid> {
    if bid != Bid::Pass {
        return Some(bid);
    }
    Bid::ALL
        .into_iter()
        .rev()
        .find(|&b| b != Bid::Pass && desk.shortfall(b).is_none())
}

impl App {
    pub fn new(profile: Profile) -> Self {
        Self {
            theme: Some(profile.theme),
            music: profile.music,
            award: Award::default(),
            lights: Lights::default(),
            muted: profile.muted,
            profile,
            warning: None,
            shift: SHIFTS[0],
            code: 0,
            turn: Turn::Solo,
            page: Page::Home,
            overlay: None,
            scroll: 0,
            hints: 0,
            inspect_first: false,
        }
    }

    pub fn track(&self) -> Option<Track> {
        if self.muted || self.quitting() {
            return None;
        }
        self.music.track(match self.page {
            Page::Home => Track::Menu,
            Page::Handoff => return None,
            _ => Track::LastBid,
        })
    }

    pub fn scene(&self) -> Scene {
        match self.page {
            Page::Home if self.overlay.is_none() => Scene::Title,
            Page::Result(_) if matches!(self.turn, Turn::Solo) => Scene::Result(self.award),
            _ => Scene::Quiet,
        }
    }

    pub fn displayed_role(&self) -> PlayerRole {
        if self.overlay == Some(Overlay::Vault) {
            PlayerRole::Lender
        } else {
            PlayerRole::Dealer
        }
    }

    pub fn quitting(&self) -> bool {
        self.overlay == Some(Overlay::Quit)
    }

    fn show(&mut self, page: Page) {
        self.page = page;
        self.award = Award::default();
        self.overlay = None;
        self.hints = 0;
        self.scroll = 0;
        self.inspect_first = false;
    }

    pub fn hypercore(&mut self) {
        self.turn = Turn::Solo;
        self.show(Page::Setup(Terms {
            stocked: false,
            premium: Some(PREMIUM),
        }));
    }

    pub fn practice(&mut self) {
        self.turn = Turn::Solo;
        self.show(Page::Route(Route::ViaHype));
    }

    pub fn start(&mut self, shift: Shift, duel: bool) {
        self.shift = shift;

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
                "P{} A {} B {} of reference\n{} / C {}",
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
                "Fall {}  Rise {}  Score {}",
                usd(r.profit[0]),
                usd(r.profit[1]),
                usd(r.score())
            ));
        }
        lines.push(format!(
            "floor-arcade last-bid-{}{} --code {}",
            self.shift.number(),
            if self.first().is_some() {
                " --duel"
            } else {
                ""
            },
            self.code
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
            Char('j') => {
                self.music = self.music.next();
                self.profile.music = self.music;
                return Effect::None;
            }
            _ => {}
        }
        if let Some(dialog) = self.overlay {
            match (dialog, key) {
                (Overlay::Abandon, Char('y')) => {
                    self.turn = Turn::Solo;
                    self.show(Page::Home);
                }
                (Overlay::PassBoth, Char('y')) => return self.confirm(),

                (Overlay::Bill, Char('l')) => {
                    self.overlay = Some(Overlay::Vault);
                    self.scroll = 0;
                }
                (Overlay::Vault, Enter | Escape | Char('v')) => {
                    self.overlay = Some(Overlay::Bill);
                    self.scroll = 0;
                }
                (Overlay::Bill | Overlay::Vault, Tab) if self.first().is_some() => {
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
            }
            Char('v') if self.inspected().is_some() => self.overlay = Some(Overlay::Bill),
            Char('c') if self.inspected().is_some() => {
                self.overlay = Some(Overlay::Card);
                return Effect::Print;
            }
            Escape | Char('m')
                if !matches!(self.turn, Turn::Solo) && !matches!(self.page, Page::Result(_)) =>
            {
                self.overlay = Some(Overlay::Abandon);
            }
            Escape | Char('m') => {
                self.turn = Turn::Solo;
                self.show(Page::Home);
            }
            Char('n') if matches!(self.page, Page::Result(_)) => {
                self.code = self.code % 9999 + 1;
                self.start(self.shift, !matches!(self.turn, Turn::Solo));
            }
            Char('r') if matches!(self.page, Page::Setup(_) | Page::Dealer(..)) => self.hypercore(),
            Char('d') if matches!(self.page, Page::Result(_)) => self.start(self.shift, true),
            Char('r') if self.page.practice() => self.practice(),
            Char('r') if matches!(self.page, Page::Result(_)) => {
                self.start(self.shift, !matches!(self.turn, Turn::Solo))
            }
            Char('r') if matches!(self.turn, Turn::Solo) && self.page.hintable() => {
                self.start(self.shift, false)
            }
            Tab if self.first().is_some() => self.inspect_first = !self.inspect_first,
            Enter
                if !matches!(self.turn, Turn::Solo)
                    && matches!(
                        self.page,
                        Page::Bids {
                            bids: [Bid::Pass, Bid::Pass],
                            ..
                        }
                    ) =>
            {
                self.overlay = Some(Overlay::PassBoth);
            }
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
            Page::Setup(terms) => match key {
                Char('f') => {
                    terms.premium = match terms.premium {
                        None => Some(PREMIUM),
                        Some(Money::ZERO) => None,
                        _ => Some(Money::ZERO),
                    }
                }
                _ => terms.stocked = select(key, &[false, true], terms.stocked),
            },
            Page::Dealer(desk, bid, route) if desk.lot().is_some() => match key {
                Up | Down | Tab | Char(' ') => {
                    if let Some(basis) = exit_basis(desk, *bid) {
                        *route = select_enabled(key, &ExitRoute::ALL, *route, |r| {
                            desk.check(basis, r).is_ok()
                        });
                    }
                }
                _ => *bid = select_enabled(key, &Bid::ALL, *bid, |b| desk.shortfall(b).is_none()),
            },
            Page::Route(route) => *route = select(key, &[Route::ViaHype, Route::Split], *route),
            Page::Extra(_, buy) => *buy = select(key, &[false, true], *buy),
            Page::Late(position, buy) if position.late().shortfall(position.free()).is_none() => {
                *buy = select(key, &[false, true], *buy)
            }
            Page::Bids { active, bids } => {
                if matches!(key, Up | Down | Tab) {
                    *active = 1 - *active;
                } else {
                    let other = bids[1 - *active];
                    bids[*active] = select_enabled(key, &Bid::ALL, bids[*active], |bid| {
                        bid.shortfall_with(other).is_none()
                    });
                }
            }
            Page::Inventory(fills, exit) if fills.tokens() > 0 => {
                *exit = select_enabled(
                    key,
                    self.shift
                        .routes(self.code, !matches!(self.turn, Turn::Solo)),
                    *exit,
                    |e| fills.route(e).is_some(),
                )
            }
            _ => {}
        }
    }

    fn confirm(&mut self) -> Effect {
        match self.page {
            Page::Setup(terms) => {
                self.show(Page::Dealer(Desk::new(terms), Bid::Pass, ExitRoute::Local))
            }
            Page::Dealer(desk, ..) if desk.lot().is_none() => self.show(Page::Home),
            Page::Dealer(mut desk, bid, route) => {
                if desk.submit(bid, route).is_err() {
                    return Effect::Play(Cue::Miss);
                }
                self.profile.finished_hyper |= desk.lot().is_none();
                self.show(Page::Dealer(desk, Bid::Pass, ExitRoute::Local));
                return Effect::Play(Cue::Commit);
            }
            Page::Home => return Effect::None,
            Page::Route(route) => self.show(Page::Extra(route, false)),
            Page::Extra(route, buy) => {
                self.profile.warmed_up = true;
                self.show(Page::Ticket(route, buy))
            }
            Page::Ticket(..) => self.start(SHIFTS[0], false),
            Page::Bids { bids, .. } => match self.shift.lock_market(self.code, bids) {
                Ok(fills) => {
                    self.show(Page::Inventory(fills, Exit::Local));
                    if bids != [Bid::Pass; 2] {
                        return Effect::Play(Cue::Commit);
                    }
                }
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
                let mut award = Award::default();
                let cue = match &self.turn {
                    Turn::First => {
                        self.turn = Turn::Second(Box::new(receipt));
                        self.show(Page::Handoff);
                        return Effect::Play(Cue::Lock);
                    }
                    Turn::Second(first) if first.score() == receipt.score() => Cue::Lock,
                    Turn::Second(_) => Cue::Win,
                    Turn::Solo => {
                        let cleared = self.profile.cleared(self.code);
                        let records = if self.code == 0 {
                            &mut self.profile.best_micros
                        } else {
                            self.profile.markets.entry(self.code).or_default()
                        };
                        let best = &mut records[self.shift.number() - 1];
                        let score = receipt.score().micros();
                        let record = best.map_or(receipt.cleared(), |prior| score > prior);
                        *best = Some(best.map_or(score, |prior| prior.max(score)));
                        award = Award {
                            record,
                            stars: u8::from(receipt.cleared()),
                            complete: cleared < SHIFTS.len()
                                && self.profile.cleared(self.code) == SHIFTS.len(),
                            delivery: position.delivery().is_some(),
                        };
                        if receipt.cleared() {
                            award.cue()
                        } else {
                            Cue::Miss
                        }
                    }
                };
                self.show(Page::Result(receipt));
                self.award = award;
                return if position.delivery().is_some() {
                    Effect::Delivery(cue)
                } else {
                    Effect::Play(cue)
                };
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
        Exit::Hedged => "Bridge and lock today's price",
    }
}

pub fn best(profile: &Profile, code: u16, shift: Shift) -> Option<Money> {
    let records = if code == 0 {
        &profile.best_micros
    } else {
        profile.markets.get(&code)?
    };
    records[shift.number() - 1].map(Money::from_micros)
}

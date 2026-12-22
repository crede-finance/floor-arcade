//! One terminal, sound stream and menu for two independent game clients.
mod dealer;
mod menu;
use dealer::app as bid;
use floor_arcade::{display::Display, storage, terminal::Key};
use menu::{GROUPS, Game, Menu, catalog, games};
mod app;
mod progress;
mod view;

use app::{App, Effect};
use clap::Parser;
use crossterm::{
    event::{self, Event},
    terminal,
};
use floor_arcade::{
    display,
    feedback::Animation,
    sound,
    sound::Music,
    terminal::{Terminal, key},
    theme,
};
use floor_engine::{Finish, Level, Phase, Puzzle, Receipt};
use progress::Progress;
use sound::{Cue, Sound};
use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
use time::{Date, OffsetDateTime, macros::format_description};

fn parse_date(value: &str) -> Result<Date, time::error::Parse> {
    Date::parse(value, format_description!("[year]-[month]-[day]"))
}

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Game name (omit for the role menu)
    game: Option<String>,
    /// List every game by role
    #[arg(long)]
    list: bool,
    /// Two players, only with last-bid-1 through last-bid-3
    #[arg(long)]
    duel: bool,
    /// Numbered market, only with last-bid-1 through last-bid-3
    #[arg(long,value_parser=clap::value_parser!(u16).range(0..=9999))]
    code: Option<u16>,
    /// Set the daily date, only with daily (YYYY-MM-DD)
    #[arg(long,value_parser=parse_date)]
    date: Option<Date>,
    /// Start silently without opening an audio device
    #[arg(long)]
    mute: bool,
    /// Show static menus, replays and results
    #[arg(long)]
    still: bool,
    /// Start without music, keeping sound effects
    #[arg(long)]
    no_music: bool,
    /// Choose a palette for this session (T cycles and saves themes)
    #[arg(long, value_enum, conflicts_with = "mono")]
    theme: Option<theme::Theme>,
    /// Substitute ASCII for block and box drawing characters
    #[arg(long)]
    ascii: bool,
    /// Start without colors (T enables them)
    #[arg(long)]
    mono: bool,
    /// Keep both progress files in this directory
    #[arg(long)]
    save_dir: Option<PathBuf>,
}

fn tick(app: &mut App, sound: &Sound) -> Duration {
    if let Some(count) = app.reveal
        && let Phase::Result(Receipt::Path { replay, .. }) = &app.round.phase
    {
        let days = replay.candles.len();
        let bell = matches!(&app.round.board.puzzle,Puzzle::Path(t) if matches!(t.finish,Finish::Bell {..}));
        if count < days + usize::from(bell) {
            app.reveal = Some(count + 1);
            if bell && count + 1 == days {
                return Duration::from_millis(780);
            }
            if count == days {
                sound.play(Cue::Lock);
                return Duration::from_millis(480);
            }
        } else {
            app.reveal = None;
            if let Effect::Play(cue) = app.result_cue() {
                sound.play(cue);
            }
        }
    }
    Duration::from_millis(155)
}

impl Args {
    fn selection(&self) -> Result<Option<Game>, String> {
        let game = self
            .game
            .as_ref()
            .map(|name| {
                catalog()
                    .find(|g| g.slug() == *name)
                    .ok_or_else(|| format!("Unknown game {name}. Try --list."))
            })
            .transpose()?;
        if self.date.is_some() && game != Some(Game::Daily) {
            return Err("--date works only with daily".into());
        }
        if (self.code.is_some() || self.duel) && !matches!(game, Some(Game::Round(_))) {
            return Err(
                "--duel and --code work only with last-bid-1, last-bid-2 or last-bid-3".into(),
            );
        }
        Ok(game)
    }
}

struct Arcade {
    menu: Menu,
    wick: App,
    dealer: bid::App,
    active: Option<Game>,
}
impl Arcade {
    fn open(&mut self, game: Game, duel: bool) {
        self.menu.focus(game);
        if self.menu.previous.is_some_and(|r| r != game.role()) {
            self.menu.switch = Some((game, duel));
            return;
        }
        self.launch(game, duel)
    }
    fn launch(&mut self, game: Game, duel: bool) {
        self.menu.switch = None;
        self.menu.previous = Some(game.role());
        self.active = Some(game);
        match game {
            Game::Wick(l) => self.wick.start(l, false),
            Game::Daily => self.wick.start(Level::Practice, true),
            Game::Warm => self.dealer.practice(),
            Game::Hyper => self.dealer.hypercore(),
            Game::Round(s) => self.dealer.start(s, duel),
            Game::Duel => self.dealer.start(floor_engine::last_bid::SHIFTS[0], true),
        }
    }
    fn home(&mut self, root: bool) {
        self.active = None;
        self.menu.switch = None;
        self.menu.abandon_to_menu = false;
        self.wick.page = app::Page::Home;
        self.wick.reveal = None;
        self.wick.overlay = None;
        if root {
            self.menu.group = None;
            self.menu.row = 0
        }
    }
    fn navigate(&mut self, k: Key) -> Effect {
        use Key::*;
        if self.menu.quit {
            match k {
                Enter | Char('q' | 'y') => return Effect::Exit,
                Escape | Char('n') => self.menu.quit = false,
                _ => {}
            }
            return Effect::None;
        }
        match k {
            Char('q') => self.menu.quit = true,
            Char('m') => self.home(true),
            Escape => {
                if self.menu.switch.take().is_none() {
                    self.menu.group = None
                }
            }
            Enter if self.menu.switch.is_some() => {
                let (game, duel) = self.menu.switch.unwrap();
                self.launch(game, duel)
            }
            _ if self.menu.switch.is_some() => {}
            Up | Down => {
                let (i, len) = if let Some(role) = self.menu.group {
                    (&mut self.menu.choice, games(role).len())
                } else {
                    (&mut self.menu.row, 6)
                };
                *i = (*i + if k == Up { len - 1 } else { 1 }) % len;
                return Effect::Play(Cue::Tap);
            }
            Char('n' | '0') if self.menu.group == Some(floor_engine::Role::Dealer) => {
                self.dealer.code = if k == Char('0') {
                    0
                } else {
                    self.dealer.code % 9999 + 1
                }
            }
            Enter | Char('1'..='9' | 'd') => {
                let digit = if let Char(c) = k {
                    c.to_digit(10).map(|d| d as usize)
                } else {
                    None
                };
                if let Some(role) = self.menu.group {
                    if let Some(&game) = games(role).get(digit.map_or(self.menu.choice, |d| d - 1))
                        && (k != Char('d') || matches!(game, Game::Round(_)))
                    {
                        self.open(game, k == Char('d'))
                    }
                } else if k != Char('d') {
                    self.menu.row = digit.unwrap_or(self.menu.row).min(5);
                    match self.menu.row {
                        0 => self.open(self.menu.resume(&self.wick, &self.dealer), false),
                        5 => self.open(Game::Daily, false),
                        n => {
                            self.menu.group = Some(GROUPS[n - 1]);
                            self.menu.choice = 0
                        }
                    }
                }
            }
            _ => {}
        }
        Effect::None
    }
    fn input(&mut self, k: Key) -> Effect {
        use Key::*;
        if matches!(k, Char('j' | 's' | 't'))
            && !self.menu.quit
            && !self.dealer.quitting()
            && self.wick.overlay != Some(app::Overlay::Quit)
        {
            let e = self.wick.input(k);
            self.dealer.theme = self.wick.theme;
            self.dealer.music = self.wick.music;
            self.dealer.muted = self.wick.muted;
            self.dealer.profile.theme = self.wick.progress.theme;
            self.dealer.profile.music = self.wick.progress.music;
            self.dealer.profile.muted = self.wick.progress.muted;
            return e;
        }
        let Some(g) = self.active else {
            return self.navigate(k);
        };
        if matches!(g, Game::Wick(_) | Game::Daily) {
            if k == Char('m') && self.wick.overlay != Some(app::Overlay::Quit) {
                self.home(true);
                return Effect::None;
            }
            let e = self.wick.input(k);
            if self.wick.page == app::Page::Home {
                self.home(false);
                if k == Enter
                    && let Some(next) = g.next()
                {
                    self.open(next, false)
                }
            }
            return e;
        }
        let ended = matches!(self.dealer.page,bid::Page::Dealer(d,..) if d.lot().is_none())
            || matches!(self.dealer.page,bid::Page::Result(r) if r.cleared() && matches!(self.dealer.turn,bid::Turn::Solo));
        if k == Char('m') && !self.dealer.quitting() {
            self.dealer.overlay = None
        }
        if matches!(k, Escape | Char('m')) && self.dealer.overlay.is_none() {
            self.menu.abandon_to_menu = k == Char('m');
        }
        let e = self.dealer.input(k);
        if self.dealer.page == bid::Page::Home {
            self.home(self.menu.abandon_to_menu && matches!(k, Char('m' | 'y')));
            if ended
                && k == Enter
                && let Some(next) = g.next()
            {
                self.open(next, false)
            }
        } else if matches!(self.dealer.page, bid::Page::Bids { .. }) && g != Game::Duel {
            let game = Game::Round(self.dealer.shift);
            self.active = Some(game);
            self.menu.focus(game)
        }
        match e {
            bid::Effect::Exit => Effect::Exit,
            bid::Effect::Play(c) => Effect::Play(c),
            bid::Effect::Print => Effect::Print,
            bid::Effect::Delivery(c) => Effect::Delivery(c),
            _ => Effect::None,
        }
    }
}

fn run(args: Args, session: &Terminal, game: Option<Game>) -> io::Result<()> {
    let lock = storage::acquire(
        args.save_dir
            .as_ref()
            .map_or_else(Progress::path, |d| Ok(d.join("wick-shift.json"))),
    )?;
    let second = storage::acquire(args.save_dir.as_ref().map_or_else(
        || storage::path("Last Bid"),
        |d| Ok(d.join("last-bid.json")),
    ))?;
    let path = lock.as_ref().map(|l| &l.path);
    let profile = second.as_ref().map(|l| &l.path);
    let mut saved = path.and_then(|p| Progress::load(p).ok());
    let mut records = profile.and_then(|p| storage::load(p).ok());
    let mut wick = App::new(
        args.date
            .unwrap_or_else(|| OffsetDateTime::now_utc().date()),
        saved.clone().unwrap_or_default(),
        args.mute,
    );
    let mut dealer = bid::App::new(records.clone().unwrap_or_default());
    if saved.is_none() {
        wick.warning = Some("Wick Shift save unavailable. Session only.".into())
    }
    if records.is_none() {
        dealer.warning = Some("Last Bid save unavailable. Session only.")
    }
    dealer.code = args.code.unwrap_or_default();
    wick.theme = display::initial_theme(args.mono, args.theme, wick.progress.theme);
    if args.no_music {
        wick.music = Music::Off
    }
    dealer.theme = wick.theme;
    dealer.muted = wick.muted;
    dealer.music = wick.music;
    let mut arcade = Arcade {
        menu: Menu::default(),
        wick,
        dealer,
        active: None,
    };
    if let Some(g) = game {
        arcade.launch(g, args.duel);
        arcade.menu.focus(g)
    }
    let mut sound = Sound::default();
    sound.set(arcade.wick.muted);
    let indexed = display::indexed();
    let mut animation = Animation::default();
    let mut next = Instant::now();
    let mut frame = Vec::new();
    let mut redraw = true;
    let mut visible = false;
    while !session.stopped() {
        let now = Instant::now();
        let a = &mut arcade.wick;
        let b = &mut arcade.dealer;
        let is_dealer = arcade
            .active
            .is_some_and(|g| g.role() == floor_engine::Role::Dealer);
        if a.reveal.is_some() && now >= next {
            next = now + tick(a, &sound);
            redraw = true
        }
        let quitting = arcade.menu.quit || b.quitting() || a.overlay == Some(app::Overlay::Quit);
        if redraw || animation.next.is_some_and(|t| t <= now) {
            let (w, h) = terminal::size()?;
            visible = display::fits(w, h);
            a.wide_terminal = w >= display::WIDE_COLS;
            frame.clear();
            sound.track(if is_dealer { b.track() } else { a.track() });
            let lights = animation.frame(
                if is_dealer { b.scene() } else { a.scene() },
                now,
                args.still,
            );
            a.lights = lights;
            b.lights = lights;
            let settings = Display {
                theme: a.theme,
                ascii: args.ascii,
                indexed,
                quitting,
                scroll: if is_dealer { b.scroll } else { 0 },
            };
            if arcade.active.is_none() {
                display::draw(&mut frame, settings, w, h, |w, h| {
                    arcade.menu.frame(a, b, w, h)
                })?;
            } else if is_dealer {
                b.scroll = display::draw(&mut frame, settings, w, h, |w, h| {
                    dealer::view::screen(b, &sound, w, h)
                })?;
            } else {
                a.scroll = view::draw(
                    &mut frame,
                    a,
                    &sound,
                    view::Output {
                        ascii: args.ascii,
                        indexed,
                    },
                    w,
                    h,
                )?;
            }
            let mut out = io::stdout().lock();
            out.write_all(&frame)?;
            out.flush()?;
            redraw = false;
        }
        let wait = [a.reveal.map(|_| next), animation.next]
            .into_iter()
            .flatten()
            .min()
            .map(|t| t.saturating_duration_since(Instant::now()))
            .unwrap_or(Duration::MAX)
            .min(Duration::from_millis(250));
        if !event::poll(wait)? {
            continue;
        }
        let input = match event::read()? {
            Event::Resize(..) => {
                redraw = true;
                continue;
            }
            Event::Key(e) => key(e),
            _ => None,
        };
        let Some(k) = input else { continue };
        if !visible && !quitting && k != Key::Char('q') {
            continue;
        }
        redraw = true;
        animation.input();
        match arcade.input(k) {
            Effect::Exit => break,
            Effect::Print => Terminal::print(&if is_dealer {
                arcade.dealer.card()
            } else {
                arcade.wick.card()
            })?,
            Effect::Play(c) => sound.play(c),
            Effect::Delivery(c) => sound.delivery(c),
            Effect::Mute => {
                sound.set(arcade.wick.muted);
                sound.play(Cue::Tap)
            }
            Effect::Reveal if args.still => {
                if let Effect::Play(c) = arcade.wick.result_cue() {
                    sound.play(c)
                }
            }
            Effect::Reveal => {
                arcade.wick.reveal = Some(0);
                next = Instant::now()
            }
            Effect::None => {}
        }
        let a = &mut arcade.wick;
        let b = &mut arcade.dealer;
        if let (Some(p), Some(prev)) = (path, &mut saved)
            && *prev != a.progress
        {
            if a.progress.save(p).is_ok() {
                prev.clone_from(&a.progress);
                a.warning = None
            } else {
                a.warning = Some("Progress is in memory only.".into())
            }
        }
        if let (Some(p), Some(prev)) = (profile, &mut records)
            && *prev != b.profile
        {
            if storage::save(p, &b.profile).is_ok() {
                prev.clone_from(&b.profile);
                b.warning = None
            } else {
                b.warning = Some("Best scores are in memory only.")
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let game = args.selection()?;
    if args.list {
        for role in GROUPS {
            println!("{}", role.name());
            for game in games(role)
                .iter()
                .copied()
                .chain((role == floor_engine::Role::Borrower).then_some(Game::Daily))
            {
                println!("  {:20} {}", game.slug(), game.title())
            }
        }
        return Ok(());
    }
    run(args, &Terminal::enter("Floor Arcade")?, game)?;
    Ok(())
}

#[cfg(test)]
fn assert_price_count(rows: &[display::Row]) {
    // Count financial figures, including both ends of a range like 96-98%.
    // Keys, step numbers and game time are navigation and context.
    let text = rows
        .iter()
        .flatten()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let prices = text.matches('$').count();
    let rates: usize = text
        .split_whitespace()
        .filter(|w| w.contains('%'))
        .map(|w| w.split('-').count())
        .sum();
    assert!(prices + rates <= 15, "Too many financial figures in {text}");
}

#[cfg(test)]
fn assert_game_copy(role: floor_engine::Role, rows: &[display::Row]) {
    let lines = rows.iter().map(|row| {
        row.iter()
            .map(|(_, part)| part.as_str())
            .collect::<String>()
    });
    let text = lines.collect::<Vec<_>>().join(" ").to_lowercase();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if role != floor_engine::Role::Borrower {
        for phrase in ["your tokens", "your floor loan"] {
            assert!(!text.contains(phrase), "{role:?} sees {phrase:?} in {text}");
        }
        for payment in text.split("you pay ").skip(1) {
            assert!(
                !payment.split(". ").next().unwrap().contains("interest"),
                "{role:?} pays interest in {text}"
            );
        }
    }
    for amount in text.split('$').skip(1) {
        assert!(
            amount.bytes().take_while(u8::is_ascii_digit).count() <= 3,
            "Ungrouped amount in {text}"
        );
    }
}

#[cfg(test)]
fn assert_plain_words(text: &str) {
    assert!(
        !text
            .as_bytes()
            .windows(2)
            .any(|s| s[0] == b'D' && s[1].is_ascii_digit()),
        "Day shorthand in {text}"
    );
    let lower = text
        .to_lowercase()
        .replace("wick shift", "")
        .replace("closing bell", "")
        .replace("closing-bell", "")
        .replace("lending vault", "")
        .replace("put strike", "");
    let words: Vec<_> = lower.split(|c: char| !c.is_ascii_alphabetic()).collect();
    for banned in [
        "margin",
        "bell",
        "wick",
        "low",
        "strike",
        "premium",
        "principal",
        "cover",
        "hedge",
        "claim",
        "vault",
        "reserve",
        "gross",
        "short",
        "shift",
        "triggered",
        "collateral",
    ] {
        assert!(!words.contains(&banned), "Found {banned} in {text}");
    }
    for banned in [
        "80% ltv",
        "forced sale",
        "financing cost",
        "net outlay",
        "screen quote",
        "resale spread",
        "hype leg",
        "standing bid",
    ] {
        assert!(!lower.contains(banned), "Found {banned} in {text}");
    }
}

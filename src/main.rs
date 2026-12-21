//! Wick Shift terminal adapter. The game progresses through discrete inputs.
//! The menu example and result replays are presentation only. Neither clock
//! should delay input or change the player's score.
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
    display, sound,
    terminal::{Terminal, key},
    theme,
};
use floor_engine::{Finish, LEVELS, Level, Phase, Puzzle, Receipt};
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
    /// Start a numbered campaign board
    #[arg(long,value_parser=clap::value_parser!(u8).range(1..=12),conflicts_with_all=["daily","practice"])]
    board: Option<u8>,
    /// Play the three-day tutorial
    #[arg(long, conflicts_with = "daily")]
    practice: bool,
    /// Play the UTC daily
    #[arg(long)]
    daily: bool,
    /// Set the challenge date (YYYY-MM-DD)
    #[arg(long,value_parser=parse_date)]
    date: Option<Date>,
    /// Start silently without opening an audio device
    #[arg(long)]
    mute: bool,
    /// Show the finished menu example and replays immediately
    #[arg(long)]
    still: bool,
    /// Start without the title score, keeping the sound effects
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
    /// Override the local progress file
    #[arg(long)]
    save: Option<PathBuf>,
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

fn run(args: Args, session: Terminal) -> io::Result<()> {
    let path = args.save.map_or_else(Progress::path, Ok);
    let loaded = path
        .as_deref()
        .map_err(|e| e.to_string())
        .and_then(|p| Progress::load(p).map_err(|e| e.to_string()));
    let mut saved = loaded.as_ref().ok().cloned();
    let day = args
        .date
        .unwrap_or_else(|| OffsetDateTime::now_utc().date());
    let mut app = App::new(day, loaded.unwrap_or_default(), args.mute);
    if saved.is_none() {
        app.warning = Some("Save unreadable. Session only. Try --save FILE.".into());
    }
    if let Some(n) = args.board {
        app.start(LEVELS[usize::from(n) - 1], false);
    } else if args.practice || args.daily {
        app.start(Level::Practice, args.daily);
    }
    app.theme = display::initial_theme(args.mono, args.theme, app.progress.theme);
    if args.no_music {
        app.music = floor_arcade::sound::Music::Off;
    }
    let output = view::Output {
        ascii: args.ascii,
        indexed: display::indexed(),
    };
    let mut sound = Sound::default();
    sound.set(app.muted);
    let mut redraw = true;
    let mut next = Instant::now();
    while !session.stopped() {
        if app.reveal.is_some() && Instant::now() >= next {
            next = Instant::now() + tick(&mut app, &sound);
            redraw = true;
        }
        if redraw {
            let (w, h) = terminal::size()?;
            app.wide_terminal = w >= 120;
            let mut frame = Vec::new();
            app.lights = floor_arcade::feedback::Animation::default().frame(
                app.scene(),
                Instant::now(),
                true,
            );
            sound.track(app.track());
            app.scroll = view::draw(&mut frame, &app, &sound, output, w, h)?;
            let mut out = io::stdout().lock();
            out.write_all(&frame)?;
            out.flush()?;
            redraw = false;
        }
        let wait = if app.reveal.is_some() {
            next.saturating_duration_since(Instant::now())
        } else {
            Duration::from_millis(250)
        };
        if !event::poll(wait)? {
            continue;
        }
        let input = match event::read()? {
            Event::Resize(_, _) => {
                redraw = true;
                continue;
            }
            Event::Key(event) => key(event),
            _ => None,
        };
        let Some(input) = input else {
            continue;
        };
        redraw = true;
        if app.page == app::Page::Home && app.overlay.is_none() {
            use floor_arcade::terminal::Key::*;
            match input {
                Enter => {
                    app.start(Level::Practice, false);
                    continue;
                }
                Char('z') => {
                    app.start(Level::Practice, true);
                    continue;
                }
                Char(ch @ 'a'..='l') => {
                    app.start(LEVELS[ch as usize - 'a' as usize], false);
                    continue;
                }
                _ => {}
            }
        }
        match app.input(input) {
            Effect::Exit => break,
            Effect::Print => Terminal::print(&app.card())?,
            Effect::Play(cue) => sound.play(cue),
            Effect::Mute => {
                sound.set(app.muted);
                sound.play(Cue::Tap);
            }
            Effect::Reveal if args.still => {
                if let Effect::Play(cue) = app.result_cue() {
                    sound.play(cue);
                }
            }
            Effect::Reveal => {
                app.reveal = Some(0);
                next = Instant::now();
            }
            Effect::Delivery(cue) => sound.delivery(cue),
            Effect::None => {}
        }
        if let (Ok(path), Some(previous)) = (&path, &mut saved)
            && *previous != app.progress
        {
            match app.progress.save(path) {
                Ok(()) => {
                    previous.clone_from(&app.progress);
                    app.warning = None;
                }
                Err(_) => app.warning = Some("Save failed. Progress is in memory only.".into()),
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    run(args, Terminal::enter("Wick Shift")?)?;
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

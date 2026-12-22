//! Last Bid has its own entry point, controls and save. No player action
//! reads a clock or asks for data outside the local simulation.
#[path = "../../dealer/mod.rs"]
mod dealer;
use dealer::{app, view};

use app::{App, Effect, Profile};
use clap::Parser;
use crossterm::{
    event::{self, Event},
    terminal,
};
use floor_arcade::{
    display::{self, Display},
    sound::{Cue, Sound},
    storage,
    terminal::{Key, Terminal, key},
    theme::Theme,
};
use floor_engine::last_bid::SHIFTS;
use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
    time::Duration,
};

#[derive(Parser)]
#[command(
    name = "last-bid",
    version,
    about = "Run an auction buyer's desk in Floor Arcade. Offline simulation."
)]
struct Args {
    #[arg(long)]
    hypercore: bool,
    #[arg(long, default_value_t = 0)]
    code: u16,
    /// Start the recorded routing puzzle
    #[arg(long, conflicts_with_all = ["shift", "duel"])]
    practice: bool,
    /// Play a numbered shift
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=SHIFTS.len() as i64))]
    shift: Option<u8>,
    /// Two players, one keyboard, identical shift (defaults to 1)
    #[arg(long)]
    duel: bool,
    /// Start without opening an audio device
    #[arg(long)]
    mute: bool,
    /// Disable the title music, keeping sound effects
    #[arg(long)]
    no_music: bool,
    /// Choose a palette for this session
    #[arg(long, value_enum, conflicts_with = "mono")]
    theme: Option<Theme>,
    /// Use ASCII equivalents for terminal graphics
    #[arg(long)]
    ascii: bool,
    /// Start without color
    #[arg(long)]
    mono: bool,
    /// Override the Last Bid profile path
    #[arg(long)]
    save: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let session = Terminal::enter("Last Bid")?;
    let path = args.save.map_or_else(|| storage::path("Last Bid"), Ok);
    let mut saved = path
        .as_ref()
        .ok()
        .and_then(|p| storage::load::<Profile>(p).ok());
    let mut app = App::new(saved.clone().unwrap_or_default());
    if saved.is_none() {
        app.warning = Some("Save unreadable. Session only. Try --save FILE.");
    }
    app.theme = display::initial_theme(args.mono, args.theme, app.profile.theme);
    if args.no_music {
        app.music = floor_arcade::sound::Music::Off;
    }
    app.code = args.code;
    app.muted |= args.mute;
    if args.hypercore {
        app.hypercore();
    } else if args.practice {
        app.practice();
    } else {
        app.start(SHIFTS[usize::from(args.shift.unwrap_or(1) - 1)], args.duel);
    }
    let mut sound = Sound::default();
    sound.set(app.muted);
    let indexed = display::indexed();
    let mut frame = Vec::new();
    let mut redraw = true;
    let mut visible = false;
    while !session.stopped() {
        if redraw {
            let (cols, rows) = terminal::size()?;
            visible = display::fits(cols, rows);
            sound.track(app.track());
            app.lights = floor_arcade::feedback::Animation::default().frame(
                app.scene(),
                std::time::Instant::now(),
                true,
            );
            let display = Display {
                theme: app.theme,
                ascii: args.ascii,
                indexed,
                quitting: app.quitting(),
                scroll: app.scroll,
            };
            frame.clear();
            app.scroll = display::draw(&mut frame, display, cols, rows, |width, height| {
                view::screen(&app, &sound, width, height)
            })?;
            let mut out = io::stdout().lock();
            out.write_all(&frame)?;
            out.flush()?;
            redraw = false;
        }
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        let input = match event::read()? {
            Event::Resize(..) => {
                redraw = true;
                continue;
            }
            Event::Key(event) => key(event),
            _ => None,
        };
        let Some(input) = input else {
            continue;
        };
        // A resize prompt must not accept a blind bid or confirm a trade.
        if !visible && !app.quitting() && input != Key::Char('q') {
            continue;
        }
        redraw = true;
        if matches!(app.page, app::Page::Home) && app.overlay.is_none() {
            match input {
                Key::Enter => {
                    app.practice();
                    continue;
                }
                Key::Char(n @ '1'..='3') => {
                    app.start(SHIFTS[n as usize - '1' as usize], args.duel);
                    continue;
                }
                _ => {}
            }
        }
        match app.input(input) {
            Effect::Delivery(cue) => sound.delivery(cue),
            Effect::Exit => break,
            Effect::Play(cue) => sound.play(cue),
            Effect::Mute => {
                sound.set(app.muted);
                sound.play(Cue::Tap);
            }
            Effect::Print => Terminal::print(&app.card())?,
            Effect::None => {}
        }
        if let (Ok(path), Some(previous)) = (&path, &mut saved)
            && *previous != app.profile
        {
            if storage::save(path, &app.profile).is_ok() {
                previous.clone_from(&app.profile);
                app.warning = None;
            } else {
                app.warning = Some("Save failed. Best scores are in memory only.");
            }
        }
    }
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

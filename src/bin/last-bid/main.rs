//! Last Bid has its own entry point, controls and save. No player action
//! reads a clock or asks for data outside the local simulation.
mod app;
mod view;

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
    app.music &= !args.no_music;
    app.muted |= args.mute;
    if args.practice {
        app.practice();
    } else if args.shift.is_some() || args.duel {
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
            sound.track(app.menu_music().then_some(floor_arcade::sound::Track::Menu));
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
        match app.input(input) {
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
mod tests;

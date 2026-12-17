//! Raw mode, interrupt handling and key normalization for both games.
use crossterm::{
    cursor::{Hide, Show},
    event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    style::ResetColor,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    error::Error,
    io::{self, IsTerminal, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Tab,
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Back,
}

/// Keep the guard alive for the entire terminal session, including error paths.
pub struct Terminal {
    stop: Arc<AtomicBool>,
}
impl Terminal {
    pub fn enter(game: &str) -> Result<Self, Box<dyn Error>> {
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(format!("{game} needs an interactive terminal. Try --help.").into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let interrupted = Arc::clone(&stop);
        ctrlc::set_handler(move || interrupted.store(true, Ordering::Relaxed))?;
        // Each game respects NO_COLOR unless the player selects a palette.
        crossterm::style::force_color_output(true);
        terminal::enable_raw_mode()?;
        let guard = Self { stop };
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(guard)
    }
    pub fn stopped(&self) -> bool {
        // A test runner can attach a PTY without making it the controlling
        // terminal. Closing it then produces POLLHUP but no SIGHUP, and
        // is_terminal() still returns true. Never consume a pending key.
        #[cfg(target_os = "macos")]
        {
            use rustix::event::{PollFd, PollFlags, Timespec, poll};
            let stdin = io::stdin();
            let mut input = [PollFd::new(&stdin, PollFlags::IN)];
            if poll(&mut input, Some(&Timespec::default())).is_ok()
                && input[0].revents().contains(PollFlags::HUP)
            {
                return true;
            }
        }
        self.stop.load(Ordering::Relaxed)
    }

    pub fn print(card: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        execute!(out, ResetColor, LeaveAlternateScreen)?;
        write!(out, "\r\n{}\r\n", card.replace('\n', "\r\n"))?;
        execute!(out, EnterAlternateScreen, Hide)
    }
}
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

pub fn key(event: KeyEvent) -> Option<Key> {
    if event.kind != KeyEventKind::Press {
        return None;
    }
    match event.code {
        KeyCode::Char('c') if event.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Key::Char('q'))
        }
        KeyCode::Char(ch) => Some(Key::Char(ch.to_ascii_lowercase())),
        KeyCode::Enter => Some(Key::Enter),
        KeyCode::Esc => Some(Key::Escape),
        KeyCode::Backspace => Some(Key::Back),
        KeyCode::Tab => Some(Key::Tab),
        KeyCode::Up => Some(Key::Up),
        KeyCode::Down => Some(Key::Down),
        KeyCode::Left => Some(Key::Left),
        KeyCode::Right => Some(Key::Right),
        _ => None,
    }
}

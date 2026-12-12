//! Wick Shift status and controls around the shared terminal frame.
use super::{App, Ink::*, Overlay, Page, Row, Sound, screen};
#[cfg(test)]
pub(super) use display::ascii;
use floor_arcade::display::{self, Display, Frame};
use std::io::{self, Write};

#[derive(Default, Clone, Copy)]
pub struct Output {
    pub ascii: bool,
    pub indexed: bool,
    pub demo: super::Demo,
}

/// Preserve both edges of the header at the minimum supported width.
fn header(app: &App, sound: &Sound, width: usize) -> Row {
    let status = sound.status();
    // Saving is immediate. Revealing the star count here would spoil the last price.
    let points = if app.reveal.is_some() {
        "REPLAY".to_owned()
    } else if app.daily && app.page == Page::Game {
        format!(
            "DAILY {}/3",
            app.progress
                .daily
                .get(&app.day.to_string())
                .copied()
                .unwrap_or_default()
        )
    } else {
        format!("{:02}/36 *", app.progress.total())
    };
    let label = " FLOOR ARCADE  WICK SHIFT";
    let tail = format!("SIM   {points}   S {status} ");
    vec![(Title, format!("{label}{tail:>n$}", n = width - label.len()))]
}

pub fn draw(
    out: &mut impl Write,
    app: &App,
    sound: &Sound,
    output: Output,
    cols: u16,
    rows: u16,
) -> io::Result<usize> {
    let settings = Display {
        theme: app.theme,
        quitting: app.overlay == Some(Overlay::Quit),
        scroll: app.scroll,
        ascii: output.ascii,
        indexed: output.indexed,
    };
    display::draw(out, settings, cols, rows, |width, height| {
        let sheet = screen(app, width, height, output.demo);
        let label = app.theme.map_or("COLOR", |t| t.label());
        let footer = format!("[T] {label:<8}  [B] boards  [M] menu  [?] help  [C] card  [Q] quit");
        let compact = format!("[T] {label:<8}  B boards  M menu  ? guide  C card  Q quit");
        let info = match app.overlay {
            Some(Overlay::Quit) => String::new(),
            Some(Overlay::Card) => format!("[T] {label:<8}  [Esc] return   [Q] quit"),
            _ if app.reveal.is_some() => format!("[T] {label:<8}  [S] sound   [Q] quit"),
            _ if footer.len() > width => compact,
            _ => footer,
        };
        Frame {
            header: header(app, sound, width),
            rows: sheet.rows,
            controls: sheet.controls,
            footer: vec![match &app.warning {
                Some(warning) => (Alert, warning.clone()),
                None => (Dim, info),
            }],
        }
    })
}

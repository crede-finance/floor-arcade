//! Wick Shift status and controls around the shared terminal frame.
use super::{App, Ink::*, Overlay, Row, Sound, screen};
#[cfg(test)]
pub(super) use display::ascii;
use floor_arcade::display::{self, Display, Frame, RoleHeader};
use std::io::{self, Write};

#[derive(Default, Clone, Copy)]
pub struct Output {
    pub ascii: bool,
    pub indexed: bool,
}

/// Preserve both edges of the header at the minimum supported width.
fn header(app: &App, _sound: &Sound, width: usize) -> Row {
    let points = if app.reveal.is_some() {
        "REPLAY".to_owned()
    } else {
        super::board_name(app)
    };
    let tail = format!("SIM   {points} ");
    app.displayed_role()
        .header(width, "WICK SHIFT", tail, format!("SIM {points}"))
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
        let sheet = screen(app, width, height);
        let label = app.theme.map_or("COLOR", |t| t.label());
        let footer = format!("[T] {label:<8}  [Esc] back  [M] menu  [?] help  [C] card  [Q] quit");
        let compact = format!("[T] {label:<8}  Esc back  M menu  ? guide  C card  Q quit");
        let info = match app.overlay {
            Some(Overlay::Quit) => String::new(),
            Some(Overlay::Card) => format!("[T] {label:<8}  [Esc] return   [Q] quit"),
            _ if app.reveal.is_some() => format!("[T] {label:<8}  [S] sound   [Q] quit"),
            None if app.round.score().is_none()
                && !matches!(app.round.phase, floor_engine::Phase::Result(_)) =>
            {
                if app.round.board.level == floor_engine::Level::Practice {
                    "H hint   V bill   ? help   Esc back   M menu   Q quit"
                } else {
                    "H hint 1 free, 2-3 cap at 2 stars   V bill  ? help  M menu  Q"
                }
                .into()
            }
            _ if footer.len() > width => compact,
            _ => footer,
        };
        Frame {
            header: header(app, sound, width),
            rows: sheet.rows,
            controls: sheet.controls,
            footer: vec![match (&app.warning, &app.notice) {
                (Some(warning), _) => (Alert, warning.clone()),
                (_, Some(notice)) => (Heading, notice.clone()),
                _ => (Dim, info),
            }],
        }
    })
}

//! Shared terminal pass. Layout uses single-cell glyphs, never ANSI byte offsets.
use crate::{
    PlayerRole,
    theme::{Ink, Ink::*, Theme},
};
use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Attribute, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use std::{
    env,
    io::{self, Write},
};

// Four cells of padding on each side at 120 terminal columns.
pub const WIDE_COLS: u16 = 120;
pub const WIDE: usize = WIDE_COLS as usize - 8;

pub type Row = Vec<(Ink, String)>;

pub fn row_width(row: &Row) -> usize {
    row.iter().map(|(_, text)| text.chars().count()).sum()
}

pub trait RoleHeader {
    fn header(self, width: usize, title: &str, detail: String, compact: String) -> Row;
    fn change(self, width: usize) -> Row;
}
impl RoleHeader for PlayerRole {
    /// Keep the role pinned above scrolling panels, even with color disabled.
    fn header(self, width: usize, title: &str, detail: String, compact: String) -> Row {
        let role = format!(" You are the {} ", self.name());
        let room = width.saturating_sub(role.len() + title.len() + 1);
        let tail = if detail.len() < room { detail } else { compact };
        vec![
            (Player(self), role),
            (Title, format!(" {title}{tail:>room$}")),
        ]
    }

    fn change(self, width: usize) -> Row {
        let label = " NEW ROLE ";
        let name = format!("  {}", self.name());
        let pad = width.saturating_sub(label.len() + name.len()) / 2;
        vec![
            (Body, " ".repeat(pad)),
            (Selected, label.into()),
            (Player(self), name),
        ]
    }
}

/// Public context for a decision. Both games keep this line within the
/// 62 content cells available on the smallest terminal.
#[derive(Clone, Copy)]
pub struct Scenario {
    pub role: PlayerRole,
    pub situation: &'static str,
}

impl Scenario {
    pub const fn new(role: PlayerRole, situation: &'static str) -> Self {
        Self { role, situation }
    }

    pub fn label(self) -> String {
        format!("You are the {}", self.role.name())
    }

    pub fn badge(self) -> (Ink, String) {
        (Player(self.role), self.label())
    }

    pub fn row(self) -> Row {
        vec![
            (Net, "You are the ".into()),
            (Player(self.role), self.role.name().into()),
            (Dim, "  │  ".into()),
            (Body, self.situation.into()),
        ]
    }

    pub fn centered(self, width: usize) -> Row {
        let mut row = self.row();
        let indent = width.saturating_sub(row_width(&row)) / 2;
        row.insert(0, (Body, " ".repeat(indent)));
        row
    }
}

#[derive(Default)]
pub struct Frame {
    pub header: Row,
    pub rows: Vec<Row>,
    pub controls: String,
    pub footer: Row,
}

#[derive(Default, Clone, Copy)]
pub struct Display {
    pub ascii: bool,
    pub indexed: bool,
    pub theme: Option<Theme>,
    pub quitting: bool,
    pub scroll: usize,
}

pub fn initial_theme(mono: bool, selected: Option<Theme>, saved: Theme) -> Option<Theme> {
    let no_color = env::var_os("NO_COLOR").is_some_and(|s| !s.is_empty());
    if mono || (no_color && selected.is_none()) {
        None
    } else {
        Some(selected.unwrap_or(saved))
    }
}

pub fn indexed() -> bool {
    env::var("TERM_PROGRAM").as_deref() == Ok("Apple_Terminal")
        || (env::var("TERM").is_ok_and(|t| t.ends_with("256color"))
            && env::var_os("COLORTERM").is_none())
}

pub use floor_engine::usd;

pub fn aligned(width: usize, left: (Ink, String), right: (Ink, String)) -> Row {
    let middle = width.saturating_sub(left.1.chars().count() + right.1.chars().count());
    vec![left, (Body, " ".repeat(middle)), right]
}

/// Keep both sides in terminal cells until the final ANSI pass. A spare
/// column can live in the gutter without moving either chart's data.
pub fn join(
    rows: &mut Vec<Row>,
    left_width: usize,
    gutter: usize,
    left: Vec<Row>,
    right: Vec<Row>,
) {
    let mut left = left.into_iter();
    let mut right = right.into_iter();
    for _ in 0..left.len().max(right.len()) {
        let mut row = left.next().unwrap_or_default();
        let used = row_width(&row);
        debug_assert!(used <= left_width);
        let pad = " ".repeat(left_width.saturating_sub(used));
        row.push((Dim, format!("{pad}{:^gutter$}", "│")));
        row.extend(right.next().unwrap_or_default());
        rows.push(row);
    }
}

pub fn paragraph(rows: &mut Vec<Row>, width: usize, ink: Ink, text: &str) {
    let mut line = String::new();
    for word in text.split_ascii_whitespace() {
        if line.chars().count() + word.chars().count() + 1 > width && !line.is_empty() {
            rows.push(vec![(ink, std::mem::take(&mut line))]);
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    rows.push(vec![(ink, line)]);
}

/// Draw a five-row bitmap title with a one-cell shadow.
pub fn marquee(width: usize, logo: &[[u8; 5]], glint: Option<usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    let masks: &[u8] = match width {
        0..=74 => &[16, 8, 4, 2, 1, 0],
        75..=101 => &[16, 16, 8, 4, 2, 1, 1, 0],
        _ => &[16, 16, 8, 8, 4, 4, 2, 2, 1, 1, 0],
    };
    let pixels = |y: usize| {
        logo.iter()
            .flat_map(|letter| {
                let bits = letter.get(y).copied().unwrap_or(0);
                let span = if *letter == [0; 5] { 3 } else { masks.len() };
                masks[..span].iter().map(move |&mask| bits & mask != 0)
            })
            .collect::<Vec<_>>()
    };
    let mut shadow = Vec::new();
    for y in 0..6 {
        let dots = pixels(y);
        let mut row: Row = vec![(Body, " ".repeat(width.saturating_sub(dots.len()) / 2))];
        for (i, &on) in dots.iter().enumerate() {
            let (ink, symbol) = if on {
                // A narrow diagonal reflection passes over the lettering
                // without moving the text, redrawing a selection or flashing.
                let ink = match glint {
                    Some(step) => match ((i + y * 2) * 24 / (dots.len() + 8)).abs_diff(step) {
                        0 => Bright,
                        1 => Heading,
                        _ => Logo,
                    },
                    None => Logo,
                };
                (ink, '█')
            } else if i > 0 && shadow.get(i - 1) == Some(&true) {
                (Ghost, '░')
            } else {
                (Ghost, ' ')
            };
            if let Some((last, s)) = row.last_mut()
                && *last == ink
            {
                s.push(symbol);
            } else {
                row.push((ink, symbol.to_string()));
            }
        }
        rows.push(row);
        shadow = dots;
    }
    rows
}

pub fn ascii(text: &str) -> String {
    // A standalone greater-than sign between two prices implies a comparison.
    // Borrow one padding cell to keep the direction of time unambiguous.
    text.replace(" →", "->")
        .replace(" ↔ ", "<->")
        .chars()
        .map(|c| match c {
            '█' | '▄' | '▀' => '#',
            '▓' => '%',
            '▒' => ':',
            '░' | '·' => '.',
            '═' => '=',
            '─' | '┄' | '━' | '–' | '−' => '-',
            '×' => 'x',
            '÷' => '/',
            '│' | '┊' => '|',
            '╔' | '╗' | '╚' | '╝' | '┐' | '┌' | '┘' | '└' | '├' | '┤' | '┼' | '┴' | '┬' => {
                '+'
            }
            '↑' => '^',
            '↓' | '▼' => 'v',
            '→' => '>',
            '←' => '<',
            '▸' => '>',
            '◆' => '*',
            '»' => '>',
            '«' => '<',
            _ => c,
        })
        .collect()
}

pub fn fits(cols: u16, rows: u16) -> bool {
    cols >= 64 && rows >= 24
}

/// Return the actual scroll offset so the next Up key always moves a row,
/// even after a resize or repeated Down at the bottom of a long guide.
pub fn draw(
    out: &mut impl Write,
    output: Display,
    cols: u16,
    rows: u16,
    build: impl FnOnce(usize, usize) -> Frame,
) -> io::Result<usize> {
    let margin = match cols {
        0..=71 => 1,
        72..=109 => 2,
        _ => 4,
    };
    let width = usize::from(cols.saturating_sub(margin * 2));
    let height = usize::from(rows);
    let palette = output.theme.map(|theme| theme.palette());
    if let Some(p) = &palette {
        let (fg, bg) = p.colors(Body, output.indexed);
        queue!(out, SetBackgroundColor(bg), SetForegroundColor(fg))?;
    }
    queue!(out, Clear(ClearType::All), MoveTo(0, 0))?;
    if !fits(cols, rows) {
        let msg = if output.quitting {
            "Quit? Y / N"
        } else {
            "Resize to 64 x 24 or larger. Q quits."
        };
        queue!(
            out,
            Print(&msg[..msg.len().min(cols.saturating_sub(1) as usize)]),
            ResetColor
        )?;
        out.flush()?;
        return Ok(0);
    }
    let sheet = build(width, height);
    let bottom = height - 3;
    let available = bottom - 2;
    let start = output
        .scroll
        .min(sheet.rows.len().saturating_sub(available));
    let mut previous = None;
    let mut put = |y: usize, row: &[(Ink, String)]| -> io::Result<()> {
        queue!(out, MoveTo(margin, y as u16))?;
        let mut left = width;
        for (ink, text) in row {
            if text.is_empty() {
                continue;
            }
            if left == 0 {
                break;
            }
            if previous != Some(*ink) {
                let emphasis = matches!(ink, Player(_) | Title | Heading | Bright | Win | Alert);
                queue!(
                    out,
                    SetAttribute(if emphasis {
                        Attribute::Bold
                    } else {
                        Attribute::NormalIntensity
                    })
                )?;
                if let Some(p) = &palette {
                    let (fg, bg) = p.colors(*ink, output.indexed);
                    queue!(out, SetForegroundColor(fg), SetBackgroundColor(bg))?;
                } else {
                    queue!(
                        out,
                        SetAttribute(if matches!(ink, Title | Selected) {
                            Attribute::Reverse
                        } else {
                            Attribute::NoReverse
                        })
                    )?;
                }
                previous = Some(*ink);
            }
            // Never truncate in the middle of a UTF-8 box edge or candle.
            let end = text.char_indices().nth(left).map_or(text.len(), |(i, _)| i);
            let visible = &text[..end];
            if output.ascii {
                queue!(out, Print(ascii(visible)))?;
            } else {
                queue!(out, Print(visible))?;
            }
            left -= visible.chars().count();
        }
        Ok(())
    };
    put(usize::from(height >= 30), &sheet.header)?;
    let visible = sheet.rows.len().min(available);
    let offset = (available - visible) / 2;
    for (i, row) in sheet.rows.iter().skip(start).take(available).enumerate() {
        put(i + 2 + offset, row)?;
    }
    let marker = if sheet.rows.len() > available {
        format!(
            " ↑↓ scroll   {}/{} ",
            start + 1,
            sheet.rows.len() - available + 1
        )
    } else {
        String::new()
    };
    put(bottom, &[(Heading, marker), (Ghost, "─".repeat(width))])?;
    put(height - 2, &[(Heading, sheet.controls)])?;
    put(height - 1, &sheet.footer)?;
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    out.flush()?;
    Ok(start)
}

//! Shared terminal pass. Layout uses single-cell glyphs, never ANSI byte offsets.
use crate::theme::{Ink, Ink::*, Theme};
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

/// Group thousands in the wide ledgers, after the engine has rounded cents.
pub fn usd(value: floor_engine::Money) -> String {
    let mut text = value.to_string();
    let end = text.find('.').unwrap_or(text.len());
    let first = if text.starts_with('-') { 2 } else { 1 };
    for i in (first + 1..end).rev().skip(2).step_by(3) {
        text.insert(i, ',');
    }
    text
}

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
        let used: usize = row.iter().map(|(_, s)| s.chars().count()).sum();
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
pub fn marquee(width: usize, logo: &[[u8; 5]]) -> Vec<Row> {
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
                (Logo, '█')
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
                let emphasis = matches!(ink, Title | Heading | Bright | Win | Alert);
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

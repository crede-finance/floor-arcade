//! Keep the objective, the action and its consequences visible together.
//! Price boards reserve room for the line and wick even during practice.
//! [output] applies the palette and glyph fallback after measuring content.
mod bidding;
mod charts;
mod comparison;

mod desk;
mod game;
mod guide;
mod planner;

mod strikes;
mod wide;
use crate::{
    app::{App, FLOOR, Overlay, Page},
    sound::Sound,
};

mod output;
mod plot;
use crate::theme::Ink;
use Ink::*;
pub use output::{Output, draw};

use floor_arcade::display::{self, Row, WIDE, aligned, usd};

fn board_name(app: &App) -> String {
    let l = app.round.board.level;
    if app.daily {
        return format!("Daily {}", app.day);
    }
    l.title().to_string()
}

#[derive(Default)]
struct Sheet {
    width: usize,
    height: usize,
    rows: Vec<Row>,
    controls: String,
}

impl Sheet {
    fn join(&mut self, left_width: usize, gutter: usize, left: Vec<Row>, right: Vec<Row>) {
        display::join(&mut self.rows, left_width, gutter, left, right);
    }

    fn columns(
        &mut self,
        left_min: usize,
        height: usize,
        build: impl FnOnce(&mut Sheet, &mut Sheet),
    ) {
        let width = left_min + (self.width - WIDE) / 2;
        let mut left = Sheet {
            width,
            height,
            ..Sheet::default()
        };
        let mut right = Sheet {
            width: self.width - width - 5,
            height,
            ..Sheet::default()
        };
        build(&mut left, &mut right);
        debug_assert!(left.rows.len() <= height && right.rows.len() <= height);
        self.join(width, 5, left.rows, right.rows);
    }

    fn separator(&mut self) {
        self.line(Dim, "─".repeat(self.width));
    }

    fn space_at(&mut self, height: usize) {
        if self.height >= height {
            self.space();
        }
    }

    /// Two header rows and three footer rows stay fixed across all screens.
    fn remaining(&self) -> usize {
        self.height.saturating_sub(5 + self.rows.len())
    }

    fn line(&mut self, ink: Ink, text: impl Into<String>) {
        self.rows.push(vec![(ink, text.into())]);
    }
    fn space(&mut self) {
        self.rows.push(vec![]);
    }
    fn gap(&mut self) {
        if self.height >= 28 {
            self.space();
        }
    }

    fn goal(&mut self, text: &str) {
        if text.chars().count() + 7 <= self.width {
            self.rows.push(vec![
                (Selected, " GOAL ".into()),
                (Heading, format!(" {text}")),
            ]);
        } else {
            self.para(Heading, &format!("GOAL   {text}"));
        }
    }
    fn center(&mut self, ink: Ink, text: &str) {
        self.line(ink, format!("{text:^width$}", width = self.width));
    }
    fn rule(&mut self, label: &str) {
        self.rows.push(vec![
            (Dim, "── ".into()),
            (Heading, label.into()),
            (
                Dim,
                format!(
                    " {}",
                    "─".repeat(self.width.saturating_sub(label.chars().count() + 4))
                ),
            ),
        ]);
    }

    fn split(&mut self, left: (Ink, String), right: (Ink, String)) {
        self.rows.push(aligned(self.width, left, right));
    }

    fn choice(&mut self, ink: Ink, text: String) {
        self.line(ink, format!("{text:<width$}", width = self.width));
    }

    fn panel(&mut self, label: &str, rows: Vec<Row>) {
        self.rows.push(vec![
            (Dim, "┌─ ".into()),
            (Heading, format!("{label} ")),
            (
                Dim,
                format!(
                    "{}┐",
                    "─".repeat(self.width.saturating_sub(label.chars().count() + 5))
                ),
            ),
        ]);
        for row in rows {
            let used: usize = row.iter().map(|(_, t)| t.chars().count()).sum();
            let gap = self.width.saturating_sub(used + 3);
            let mut line = vec![(Dim, "│ ".to_owned())];
            line.extend(row);
            line.push((Dim, format!("{}│", " ".repeat(gap))));
            self.rows.push(line);
        }
        self.line(Dim, format!("└{}┘", "─".repeat(self.width - 2)));
    }

    fn para(&mut self, ink: Ink, text: &str) {
        display::paragraph(&mut self.rows, self.width, ink, text);
    }
}

fn screen(app: &App, width: usize, height: usize) -> Sheet {
    let mut sheet = Sheet {
        width,
        height,
        ..Sheet::default()
    };
    if let Some(overlay) = app.overlay {
        sheet.dialog(app, overlay);
    } else if app.page == Page::Home {
        sheet.rule("WICK SHIFT");
        for (i, l) in floor_engine::LEVELS.iter().enumerate() {
            sheet.line(
                Body,
                format!(
                    "{}   {}    {}",
                    char::from(b'A' + i as u8),
                    l.role().name(),
                    l.title()
                ),
            );
        }
        sheet.controls = "Enter practice    A-L board    Z daily    Q quit".into();
    } else {
        sheet.game(app);
    }
    sheet
}

impl Sheet {
    fn pad_to(&mut self, n: usize) {
        while self.rows.len() < n {
            self.space()
        }
    }
}

#[cfg(test)]
mod tests;

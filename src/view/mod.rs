//! Keep the objective, the action and its consequences visible together.
//! Price boards reserve room for the line and wick even during practice.
//! [output] applies the palette and glyph fallback after measuring content.
mod bidding;
mod briefing;
mod cabinet;
mod charts;
mod comparison;
mod demo;
mod desk;
mod game;
mod guide;
mod planner;
mod previews;
mod strikes;
mod wide;
use crate::{
    app::{ARCADE, App, FLOOR, Overlay, Page},
    sound::Sound,
};
mod menu;
mod output;
mod plot;
use crate::theme::Ink;
use Ink::*;
pub use demo::Demo;
#[cfg(test)]
use floor_engine::{Level, Phase, Puzzle};
pub use output::{Output, draw};

use floor_arcade::display::{self, Row, WIDE, aligned, usd};

pub use floor_arcade::display::WIDE_COLS;

fn board_name(app: &App) -> String {
    let level = app.round.board.level;
    let number = if app.daily {
        format!("UTC {}", app.day)
    } else {
        level
            .number()
            .map_or_else(|| "P".into(), |n| format!("{n:02}"))
    };
    format!("{number}  {}", level.title())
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
            self.para(Heading, text);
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

    fn ink_choice(&mut self, ink: Ink, text: String) {
        self.line(ink, format!("{text:<width$}", width = self.width));
    }

    fn choice(&mut self, selected: bool, text: String) {
        let ink = if selected { Selected } else { Body };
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

fn screen(app: &App, width: usize, height: usize, demo: Demo) -> Sheet {
    let mut sheet = Sheet {
        width,
        height,
        ..Sheet::default()
    };
    if let Some(overlay) = app.overlay {
        sheet.dialog(app, overlay);
    } else {
        sheet.page(app, demo);
    }
    sheet
}

impl Sheet {
    fn page(&mut self, app: &App, demo: Demo) {
        match app.page {
            Page::Home => self.home(app, demo),
            Page::Game => self.game(app),
            Page::Boards(i) => self.boards(app, i),
            Page::Complete if self.width >= WIDE => self.wide_complete(app),
            Page::Complete => self.complete(app),
        }
    }
}

#[cfg(test)]
mod tests;

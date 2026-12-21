//! Short, adjacent explanations for the wide terminal. Each panel is laid out
//! in cells before color is applied. Vertical whitespace is expendable, data
//! and chart rows are not.
mod decisions;

mod loans;
mod receipts;

use super::{App, FLOOR, Ink, Ink::*, Row, Sheet, aligned, board_name, plot, usd};
use floor_engine::{Choice, DAYS, Desk, Level, Loan, Money, Phase, Puzzle, Receipt, Replay};

fn dollars(amount: Money) -> String {
    let value = usd(amount);
    if value.contains('.') {
        value
    } else {
        format!("{value}.00")
    }
}

/// Round only the final bar length, so the stacked segments add up to the
/// panel width even when a payment includes fractional cents.
fn share(width: usize, value: Money, total: Money) -> usize {
    ((value.micros() * width as i64 + total.micros() / 2) / total.micros()) as usize
}

fn badge(label: &str, text: impl Into<String>, ink: Ink) -> Row {
    vec![
        (Selected, format!(" {label} ")),
        (ink, format!("  {}", text.into())),
    ]
}

impl Sheet {
    fn caption(&mut self, label: &str, title: impl Into<String>, tail: impl Into<String>) {
        let mut row = vec![(Selected, format!(" {label} "))];
        row.extend(aligned(
            self.width - label.len() - 2,
            (Heading, format!("  {}", title.into())),
            (Net, tail.into()),
        ));
        self.rows.push(row);
        if self.height >= 25 {
            self.separator();
        }
        self.space_at(27);
    }

    fn section(&mut self, title: &str, tail: impl Into<String>) {
        self.split((Heading, title.into()), (Net, tail.into()));
    }

    fn amount(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.split((Body, label.into()), (Heading, value.into()));
    }

    fn total(&mut self, label: &str, value: impl Into<String>, ink: Ink) {
        self.split((Heading, label.into()), (ink, value.into()));
    }

    fn spread(&mut self, lead: Option<Row>, build: impl FnOnce(&mut Sheet, &mut Sheet)) {
        let normal = if lead.is_some() { 17 } else { 19 };
        if let Some(row) = lead {
            self.rows.push(row);
            self.space_at(29);
        }
        let footer = 1 + usize::from(self.height >= 26) + usize::from(self.height >= 28);
        let room = (self.remaining() - footer).min(normal);
        self.columns(54, room, |left, right| {
            build(left, right);
            for sheet in [left, right] {
                sheet.fit_panel();
            }
        });
        self.space_at(28);
        if self.height >= 26 {
            self.separator();
        }
    }

    fn fit_panel(&mut self) {
        // Only Sheet::space generates empty rows. Diagrams paint their own
        // blank cells so compacting a 24-line window cannot shift an axis.
        while self.rows.len() > self.height {
            let Some(i) = self.rows.iter().rposition(Vec::is_empty) else {
                break;
            };
            self.rows.remove(i);
        }
        self.pad_to(self.height);
    }

    fn meter(&mut self, used: usize, ink: Ink, other: Ink) {
        self.rows.push(vec![
            (ink, "█".repeat(used)),
            (other, "░".repeat(self.width - used)),
        ]);
    }
}

fn funding_label(app: &App) -> &'static str {
    if app.displayed_role() == floor_engine::Role::Lender {
        "WHEN YOU LENT"
    } else {
        "WHEN YOU BORROWED"
    }
}

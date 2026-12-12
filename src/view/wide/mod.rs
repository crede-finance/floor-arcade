//! Short, adjacent explanations for the wide terminal. Each panel is laid out
//! in cells before color is applied. Vertical whitespace is expendable, data
//! and chart rows are not.
mod decisions;
mod finish;
mod guide;
mod loans;
mod receipts;
mod replay;

use super::{
    App, Demo, FLOOR, Ink, Ink::*, Overlay, Page, Row, Sheet, aligned, board_name, plot, usd,
};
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
    pub(super) fn wide_dialog(&mut self, app: &App, overlay: Overlay) {
        match overlay {
            Overlay::Help => self.field_guide(app, false),
            Overlay::Hint => self.field_guide(app, true),
            Overlay::Bill => self.loan_desk(app),
            Overlay::Card => self.wide_card(app),
            Overlay::Quit => self.wide_quit(app),
        }
    }

    /// The existing planners and settled price comparison already have wide
    /// variants. Handle the other phases before those screens add their title.
    pub(super) fn wide_stage(&mut self, app: &App) -> bool {
        match (&app.round.board.puzzle, &app.round.phase) {
            (Puzzle::Decision(desk @ (Desk::Credit | Desk::Headroom)), Phase::Choose(i)) => {
                self.decision(app, *desk, *i)
            }
            (Puzzle::Decision(desk), Phase::Result(Receipt::Decision(report))) => {
                self.desk_receipt(app, *desk, report, false)
            }
            (Puzzle::Path(tape), Phase::Result(Receipt::Path { replay, .. })) => {
                if let Some(count) = app.reveal {
                    self.running(app, replay, tape.finish, count);
                } else if app.round.board.level == Level::Practice {
                    self.practice_result(app, replay);
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        true
    }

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

    fn end_note(&mut self, text: impl Into<String>, tag: impl Into<String>) {
        self.split((Heading, text.into()), (Net, tag.into()));
    }

    fn meter(&mut self, used: usize, ink: Ink, other: Ink) {
        self.rows.push(vec![
            (ink, "█".repeat(used)),
            (other, "░".repeat(self.width - used)),
        ]);
    }

    fn result_keys(&mut self, app: &App, retry: &str) {
        self.controls = if app.round.score().is_none() {
            format!("[ENTER] retry    {retry}    [H] hint    [V] loan desk")
        } else {
            let action = if app.progress.complete() && !app.daily {
                "finish campaign"
            } else {
                "continue"
            };
            format!("[ENTER] {action}    [R] replay    [C] print    [V] loan desk")
        };
    }

    fn grade(&self, app: &App, miss: impl Into<String>) -> Row {
        match app.round.score() {
            None => badge("MISS", miss, Alert),
            Some(0) => badge("PRACTICE SOLVED!", "Ready for board 1", Win),
            Some(stars) => {
                let score = format!(
                    "{}   {stars} / 3 stars     Attempts {}   Hints {}",
                    super::cabinet::stars(stars),
                    app.round.attempts,
                    app.round.hints
                );
                badge("PUZZLE SOLVED!", score, Win)
            }
        }
    }
}

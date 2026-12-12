//! Planning and replay use the same path. A player can follow a particular
//! day from its movable card through the wick to the two exact prices below.
use super::{
    Ink::*,
    Row, Sheet,
    plot::{Columns, Plot, Scale},
};
use floor_engine::{Finish, Money, Replay};

pub(super) enum View {
    Plan {
        focus: usize,
        picked: Option<usize>,
    },
    Week {
        focus: usize,
        picked: Option<usize>,
        from: Option<usize>,
    },
    Replay(usize),
    Review,
}

pub(super) fn clearance(gap: Money) -> String {
    match gap.cmp(&Money::ZERO) {
        std::cmp::Ordering::Less => format!("{} below", Money::ZERO - gap),
        std::cmp::Ordering::Greater => format!("{gap} above"),
        std::cmp::Ordering::Equal => "on".to_owned(),
    }
}

pub(super) fn sale_range(r: &Replay) -> String {
    format!(
        "80% LTV   {} → {}",
        r.candles[0].line,
        r.candles.last().unwrap().line
    )
}

pub(super) fn bounds(finish: Finish) -> Option<(i32, i32)> {
    match finish {
        Finish::Close => None,
        Finish::Bell { low, high, .. } => Some((low, high)),
    }
}

impl Sheet {
    /// A single arrow follows the picked card. Once staged, both ends
    /// point at the pair that changed places.
    fn week_heading(&mut self, columns: Columns, focus: usize, from: Option<usize>, picked: bool) {
        let preview = from.is_some() && picked;
        let title = if preview {
            " CURRENT WEEK "
        } else {
            " THIS WEEK "
        };
        self.split(
            (Selected, title.into()),
            (Net, "▼ Wick low    ◆ Close    X Sale".into()),
        );
        if let Some(from) = from {
            let a = columns.center(from);
            let b = columns.center(focus);
            let left = if preview && a < b { '┌' } else { '▼' };
            let right = if preview && a > b { '┐' } else { '▼' };
            self.line(
                if preview { Line } else { Net },
                format!(
                    "{}{left}{}{right}",
                    " ".repeat(a.min(b)),
                    "─".repeat(a.abs_diff(b) - 1)
                ),
            );
        } else {
            self.space();
        }
    }

    /// Reserve the price trace before optional whitespace. The planner and
    /// tutorial always have a diagram, including in an 80 by 24 terminal.
    pub(super) fn path(&mut self, r: &Replay, view: View, finish: Finish, room: usize) {
        let n = r.candles.len();
        let bell = bounds(finish);
        let columns = Columns::new(self.width, n + usize::from(bell.is_some()));
        let (focus, picked, visible) = match view {
            View::Plan { focus, picked } | View::Week { focus, picked, .. } => {
                (Some(focus), picked, n)
            }
            View::Replay(count) => (count.checked_sub(1), None, count),
            View::Review => (Some(r.critical_day()), None, usize::MAX),
        };
        let wide = matches!(view, View::Week { .. });
        let spaced = wide && room >= 17;
        if let View::Week { focus, from, .. } = view {
            self.week_heading(columns, focus, from, picked.is_some());
        } else {
            self.split(
                (Line, sale_range(r)),
                (Heading, "▼ Wick low   ◆ Close   X Sale".into()),
            );
        }

        let card = |i: usize, width: usize, part: usize| -> Row {
            if i == n {
                let content = match part {
                    0 => "BELL",
                    1 if visible <= n => "?",
                    _ => "",
                };
                return vec![(Heading, format!("{content:^width$}"))];
            }
            let active = Some(i) == focus;
            let held = Some(i) == picked;
            let frame = if held {
                Selected
            } else if active {
                Line
            } else if matches!(view, View::Week { from: Some(day), .. } if day == i) {
                Net
            } else {
                Dim
            };
            let card = r.candles[i].card;
            let inner = width - 3;
            let (left, right, color, value) = match part {
                0 => {
                    let key = if held {
                        format!("[{}]", i + 1)
                    } else if active {
                        format!(">{}<", i + 1)
                    } else {
                        format!(" {} ", i + 1)
                    };
                    (
                        '┌',
                        '┐',
                        if active { Selected } else { Body },
                        format!("{key:─^inner$}"),
                    )
                }
                1 => {
                    let ink = if card.change > 0 { Up } else { Down };
                    let amount = if wide && card.change < 0 {
                        format!("−{}", card.change.abs())
                    } else {
                        format!("{:+}", card.change)
                    };
                    ('│', '│', ink, format!("{amount:^inner$}"))
                }
                _ => {
                    let dip = if card.wick > 0 {
                        format!("↓{}", card.wick)
                    } else {
                        String::new()
                    };
                    (
                        '└',
                        '┘',
                        if card.wick > 0 { Line } else { frame },
                        format!("{dip:─^inner$}"),
                    )
                }
            };
            vec![
                (frame, left.to_string()),
                (
                    if held {
                        Selected
                    } else if wide && active && part > 0 {
                        Bright
                    } else {
                        color
                    },
                    value,
                ),
                (frame, right.to_string()),
                (Dim, " ".into()),
            ]
        };
        for (part, title) in ["DAY", "MOVE", "WICK"].into_iter().enumerate() {
            self.rows
                .push(columns.row(title, |i, width| card(i, width, part)));
        }
        if spaced {
            self.space();
        }
        let fixed = 6 + usize::from(wide) + 2 * usize::from(spaced);
        let rows = room.saturating_sub(fixed).clamp(4, 25);
        let plot = Plot {
            replay: r,
            columns,
            scale: Scale::new(r, bell, rows, false),
            visible,
        };
        self.rows.extend(plot.trace(focus.filter(|_| wide)));
        if spaced {
            self.space();
        }
        for title in ["LOW", "CLOSE"] {
            self.rows.push(columns.row(title, |i, width| {
                let (ink, price) = if i >= visible {
                    (
                        Dim,
                        if i == n && title == "CLOSE" {
                            "?"
                        } else {
                            "·"
                        }
                        .to_owned(),
                    )
                } else if i == n {
                    (
                        Bright,
                        if title == "CLOSE" {
                            format!("${}", r.price)
                        } else {
                            String::new()
                        },
                    )
                } else {
                    let c = r.candles[i];
                    let price = if title == "LOW" { c.low } else { c.close };
                    let ink = if title == "LOW" && r.sale == Some(i) {
                        Selected
                    } else if focus == Some(i) {
                        Bright
                    } else {
                        Body
                    };
                    (ink, format!("${price}"))
                };
                vec![(ink, format!("{price:^width$}"))]
            }));
        }
    }

    /// The inspector describes the draft, without evaluating the secret bell
    /// or grading the solution. A later low never becomes a second sale.
    pub(super) fn inspect(&mut self, r: &Replay, day: usize, boxed: bool) {
        let c = r.candles[day];
        let side = clearance(c.clearance());
        let status = match r.sale {
            None => "Margin holds".into(),
            Some(i) => format!("Margin sells D{}", i + 1),
        };
        let title = match r.sale {
            Some(i) if i == day => "FIRST SALE",
            None if day == r.critical_day() => "CLOSEST LOW",
            _ => "INSPECT",
        };
        let label = format!("DAY {}", day + 1);
        let prices = format!("Open ${}  →  Low ${}  →  Close ${}", c.open, c.low, c.close);
        let stats = vec![(Heading, format!("{label}    ")), (Body, prices)];
        let detail = vec![
            (
                if r.sale.is_some() { Alert } else { Win },
                format!("{status}   "),
            ),
            (Body, format!("Low is {side} the {} line.", c.line)),
        ];
        if boxed {
            self.panel(title, vec![stats, detail]);
        } else {
            self.rows.extend([stats, detail]);
        }
    }
}

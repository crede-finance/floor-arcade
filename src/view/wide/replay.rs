//! Both tracks use the same timeline and public scale. The clock reveals a
//! day once, even though its candles and the sale appear in different panes.
use super::super::charts::{bounds, clearance};
use super::*;
use floor_engine::Finish;
use plot::{Columns, Plot, Scale, Track};

impl Sheet {
    pub(super) fn running(&mut self, app: &App, replay: &Replay, finish: Finish, count: usize) {
        let days = replay.candles.len();
        let bell = bounds(finish);
        let stage = match bell {
            Some(_) if count > days => format!("BELL   ${}", replay.price),
            Some(_) if count == days => "AWAITING THE BELL".into(),
            _ => format!("DAY {count} OF {days}"),
        };
        self.caption("REPLAY", board_name(app), stage);
        if app.round.board.level == Level::Practice {
            self.practice_week(replay, count, None);
            self.line(
                Heading,
                "Watch the lows. A day can close up after the margin loan sells.",
            );
        } else {
            self.spread(None, |l, r| {
                let width = l.width.min(r.width);
                let plots = Plot {
                    replay,
                    visible: count,
                    columns: Columns::new(width, days + usize::from(bell.is_some())),
                    scale: Scale::new(replay, bell, l.height - 7, true),
                };
                l.moving_track(&plots, Track::Margin, bell);
                r.moving_track(&plots, Track::Floor, bell);
            });
            match bell {
                Some(_) if count > days => self.end_note(
                    format!(
                        "Bell   ${}   /   Put payout   {}",
                        replay.price,
                        usd(replay.loan.payout(replay.price))
                    ),
                    format!("Floor financing cost   {}", dollars(replay.cost())),
                ),
                Some((low, high)) => self.end_note(
                    if count < days {
                        "Same price path. Watch what happens to each loan."
                    } else {
                        "One final print decides the put payout."
                    },
                    format!("Possible bells   ${low} or ${high}"),
                ),
                None => self.end_note(
                    "Floor keeps the same bill in any order.",
                    "SAME WEEK   /   50 TOKENS",
                ),
            }
        }
        self.controls = "[ENTER] skip replay".into();
    }

    fn moving_track(&mut self, chart: &Plot<'_>, track: Track, bell: Option<(i32, i32)>) {
        let r = chart.replay;
        let count = chart.visible;
        let days = r.candles.len();
        let sale = r.sale.filter(|&s| s < count);
        let held = format!("HELD   /   {} TOKENS", r.loan.tokens);
        let revealed = count >= days + usize::from(bell.is_some());
        match track {
            Track::Margin => match sale {
                Some(i) => self.total("MODEL MARGIN", format!("SOLD   /   DAY {}", i + 1), Alert),
                None => self.total("MODEL MARGIN", held, Win),
            },
            Track::Floor => self.total("FLOOR LOAN", held, Win),
        }
        self.space();
        self.rows.push(chart.columns.row("DAY", |i, w| {
            let label = if i == days {
                "BELL".into()
            } else {
                format!("D{}", i + 1)
            };
            vec![(
                if i + 1 == count {
                    Selected
                } else if i < count {
                    Net
                } else {
                    Dim
                },
                format!("{label:^w$}"),
            )]
        }));
        let mut rows = chart.candles(track);
        if let Some((lo, hi)) = bell
            && !revealed
        {
            // Reserve both possible prints until the bell. Showing a single
            // placeholder at the actual price would give away the ending.
            let line = r.candles.last().unwrap().line;
            for price in [lo, hi] {
                let band = chart.scale.price(price, line);
                let w = chart.columns.width(days);
                *rows[band].last_mut().unwrap() = (Net, format!("{:^w$}", "?"));
            }
        }
        self.rows.extend(rows);
        self.separator();
        match track {
            Track::Margin => {
                if let Some(i) = sale {
                    let c = r.candles[i];
                    self.total(
                        &format!("Day {} low   ${}", i + 1, c.low),
                        format!("Sold at {}", c.line),
                        Alert,
                    );
                    self.space();
                    self.line(
                        Heading,
                        if count == i + 1 {
                            "Margin sold on the way down."
                        } else {
                            "Faded prices came after the sale."
                        },
                    );
                } else if count > 0 {
                    let c = r.candles[count.min(days) - 1];
                    self.amount("Lowest price today", format!("${}", c.low));
                    self.space();
                    self.total("Sale line", dollars(c.line), Bright);
                } else {
                    self.line(Net, "Waiting for the first low.");
                }
            }
            Track::Floor => {
                let put = if revealed {
                    format!("Put paid   {}", usd(r.loan.payout(r.price)))
                } else {
                    "Put payout   ?".into()
                };
                self.total(&format!("Strike   ${}", r.loan.strike), put, Bright);
                self.space();
                self.line(Win, "The wick cannot trigger a Floor sale.");
            }
        }
    }

    pub(super) fn practice_result(&mut self, app: &App, r: &Replay) {
        self.caption("RESULT", board_name(app), "PRACTICE   /   UNSCORED");
        let reason = r
            .sale
            .map(|i| {
                format!(
                    "Day {} low   ${}   /   Margin sold at {}.",
                    i + 1,
                    r.candles[i].low,
                    r.candles[i].line
                )
            })
            .unwrap_or_default();
        let grade = self.grade(app, reason);
        self.practice_week(r, r.candles.len(), Some(grade));
        self.end_note(
            if r.sale.is_some() {
                "Try again. Keep every low above the sale line."
            } else {
                "You held all 50 tokens through the dip."
            },
            "Floor keeps the same bill in any order.",
        );
        self.result_keys(app, "[1–3] pick a day");
    }

    fn practice_week(&mut self, r: &Replay, count: usize, grade: Option<Row>) {
        let review = grade.is_some();
        let day = if review {
            r.critical_day()
        } else {
            count.saturating_sub(1)
        };
        self.spread(grade, |l, right| {
            let columns = Columns::new(l.width, r.candles.len());
            l.section("YOUR THREE DAYS", "START   $180");
            l.space();
            for label in ["DAY", "MOVE", "WICK"] {
                l.rows.push(columns.row(label, |i, w| {
                    let card = r.candles[i].card;
                    let value = match label {
                        "DAY" => (i + 1).to_string(),
                        "MOVE" => format!("{:+}", card.change),
                        _ if card.wick > 0 => format!("↓${}", card.wick),
                        _ => "·".into(),
                    };
                    vec![(if i == day { Bright } else { Net }, format!("{value:^w$}"))]
                }));
            }
            l.separator();
            l.space();
            let chart = Plot {
                replay: r,
                columns,
                scale: Scale::new(r, None, l.height - 10, false),
                visible: count,
            };
            l.rows.extend(chart.trace(None));
            l.space();
            let status = if r.sale.is_some_and(|s| s < count) {
                "Margin sold"
            } else {
                "Margin held"
            };
            l.section(status, "Floor held 50 tokens");
            if count == 0 {
                right.line(Heading, "Watch the first low.");
                return;
            }
            let c = r.candles[day];
            let sold = r.sale == Some(day);
            let summary = if sold {
                "FIRST SALE"
            } else if review {
                "CLOSEST LOW"
            } else {
                "REPLAY"
            };
            right.total(
                &format!("DAY {}   /   {summary}", day + 1),
                clearance(c.clearance()),
                if sold { Alert } else { Win },
            );
            right.space();
            right
                .rows
                .extend(plot::day_chart(c, sold, right.width, right.height - 5));
            right.separator();
            right.space();
            right.line(Heading, "The wick travels with its card when you swap.");
        });
    }
}

//! After replay the same market is drawn twice. Both tracks share a single
//! plot so resizing cannot change the relative position of a wick or bell.
use super::{
    Ink::*,
    Row, Sheet, WIDE, aligned,
    charts::bounds,
    plot::{Columns, Plot, Scale, Track},
};
use floor_engine::{Finish, Money, Replay};

// Each half needs room for at least five cells per day including the bell.
const DIVIDER: usize = 4;

impl Sheet {
    pub(super) fn comparison(&mut self, r: &Replay, finish: Finish, room: usize) {
        let bell = bounds(finish);
        let count = r.candles.len() + usize::from(bell.is_some());
        let plot = |width, height, paired| Plot {
            replay: r,
            columns: Columns::new(width, count),
            scale: Scale::new(r, bell, height, paired),
            visible: usize::MAX,
        };
        let panel = (self.width - DIVIDER) / 2;
        if self.width >= WIDE && room >= 11 {
            // Reserve two headings, a three-line bill and a two-line recap.
            let spacious = room >= 16;
            let height = (room - 7 - 2 * usize::from(spacious)).min(16);
            let market = plot(panel, height, true);
            self.side_by_side(&market, panel, spacious);
            return;
        }

        // Short, narrow panes retain the price trace and both exact costs.
        let bill = costs(r);
        let space = room.saturating_sub(bill.len());
        if space >= 11 {
            let market = plot(self.width, ((space - 3) / 2).min(16), true);
            self.rows.push(market.days());
            for track in [Track::Margin, Track::Floor] {
                self.rows.push(heading(r, track, self.width));
                self.rows.extend(market.candles(track));
            }
        } else if space >= 5 {
            let market = plot(self.width, space - 1, false);
            self.rows.push(market.days());
            self.rows.extend(market.trace(None));
        }
        self.rows.extend(bill);
    }

    fn side_by_side(&mut self, plot: &Plot<'_>, width: usize, spacious: bool) {
        let r = plot.replay;
        if spacious {
            self.space();
        }
        // Any odd cell belongs in the divider. Equal column widths keep both
        // copies of the market on the same day boundaries.
        let separator = self.width - width * 2;
        let margin = plot.loan_panel(Track::Margin, width);
        let floor = plot.loan_panel(Track::Floor, width);
        self.join(width, separator, margin, floor);
        if spacious {
            self.space();
        }
        self.line(Dim, "─".repeat(self.width));
        let recap = movement(r).unwrap_or_else(|| {
            let i = r.critical_day();
            format!(
                "Closest low on day {}   {} above the sale line",
                i + 1,
                r.candles[i].clearance()
            )
        });
        self.split(
            (
                Net,
                format!(
                    "{} TOKENS   /   SAME {} DAYS",
                    r.loan.tokens,
                    r.candles.len()
                ),
            ),
            (Win, recap),
        );
    }
}

impl Plot<'_> {
    fn loan_panel(&self, track: Track, width: usize) -> Vec<Row> {
        let r = self.replay;
        let mut rows = vec![heading(r, track, width), self.days()];
        rows.extend(self.candles(track));
        rows.push(vec![(Dim, "─".repeat(width))]);
        let (amount, outcome) = match track {
            Track::Margin => (r.margin_interest(), margin_outcome(r)),
            Track::Floor => (
                r.cost(),
                format!(
                    "Held to ${}. Premium {} and put payout {}.",
                    r.price,
                    r.loan.premium,
                    r.loan.payout(r.price)
                ),
            ),
        };
        rows.push(aligned(
            width,
            (Heading, "Financing cost".into()),
            (Bright, amount.to_string()),
        ));
        rows.push(vec![(Body, outcome)]);
        rows
    }

    fn days(&self) -> Row {
        self.columns.row("DAY", |i, width| {
            let text = if i == self.replay.candles.len() {
                "BELL".to_owned()
            } else {
                (i + 1).to_string()
            };
            vec![(Heading, format!("{text:^width$}"))]
        })
    }
}

fn heading(r: &Replay, track: Track, width: usize) -> Row {
    let (label, status) = match track {
        Track::Margin => (
            " MODEL MARGIN ",
            r.sale.map_or_else(
                || {
                    format!(
                        "Held to expiry   D{} line {}",
                        r.candles.len(),
                        r.candles.last().expect("replay has days").line
                    )
                },
                |i| {
                    format!(
                        "D{} low ${}   X {}   ░ After sale",
                        i + 1,
                        r.candles[i].low,
                        r.candles[i].line
                    )
                },
            ),
        ),
        Track::Floor => (
            " FLOOR LOAN ",
            format!("Held to ${}   ═ Strike ${}", r.price, r.loan.strike),
        ),
    };
    aligned(width, (Selected, label.into()), (Heading, status))
}

fn margin_outcome(r: &Replay) -> String {
    r.sale.map_or_else(
        || format!("Held to expiry at ${}", r.price),
        |i| {
            format!(
                "D{} sold at {} → ${} close",
                i + 1,
                r.candles[i].line,
                r.candles[i].close
            )
        },
    )
}

/// The price change after a sale is separate from the financing cost.
fn movement(r: &Replay) -> Option<String> {
    r.missed_move().map(|delta| {
        if delta >= Money::ZERO {
            format!("Lost rebound {delta}")
        } else {
            format!("Avoided decline {}", Money::ZERO - delta)
        }
    })
}

/// The loan desk and stacked comparison share the same compact receipt.
pub(super) fn costs(r: &Replay) -> Vec<Row> {
    let mut rows = vec![
        vec![(Net, "LOAN     FINANCING COST     OUTCOME".into())],
        vec![(
            Heading,
            format!(
                "Margin   {:<19}{}",
                r.margin_interest().to_string(),
                margin_outcome(r)
            ),
        )],
        vec![(
            Bright,
            format!(
                "Floor    {:<19}Put {} at ${}   Premium {}",
                r.cost().to_string(),
                r.loan.payout(r.price),
                r.price,
                r.loan.premium
            ),
        )],
    ];
    if let Some(move_text) = movement(r) {
        rows.push(vec![(
            Heading,
            format!("         {move_text} on {} tokens", r.loan.tokens),
        )]);
    }
    rows
}

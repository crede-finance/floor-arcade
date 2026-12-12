//! Eight-row illustrations shared by the home screen and board selector.
//! Only a fixed loan has a public week. A forecast or bell shows the choices
//! the player can see at lock time, never an optimized plan or a realized price.
use super::{
    Ink::*,
    Row, Sheet, aligned,
    charts::sale_range,
    plot::{Columns, Diagram, Plot, Scale},
    usd,
};
use floor_engine::{Choice, Desk, Loan, Outlook, Puzzle, Tape, auction::Curve};

fn strikes(loans: impl IntoIterator<Item = Loan>) -> String {
    let prices = loans
        .into_iter()
        .map(|loan| format!("${}", loan.strike))
        .collect::<Vec<_>>()
        .join("    ");
    format!("Strike choices    {prices}")
}

impl Sheet {
    /// The board selector has an extra row for terms beneath the diagram.
    pub(super) fn preview_diagram(&mut self, puzzle: &Puzzle) -> Row {
        let start = self.rows.len();
        let terms = match puzzle {
            Puzzle::Path(tape) => match tape.outlook() {
                None => self.starting_week(tape),
                Some(Outlook::Forecast { low, high }) => self.premium_bars(&tape.loans, low, high),
                Some(Outlook::Bell { low, high }) => self.possible_bells(&tape.loans, low, high),
            },
            Puzzle::Decision(desk) => match desk {
                Desk::Storm | Desk::Surplus => self.ask_preview(*desk),
                Desk::BuyBack => self.repay_or_default(*desk),
                Desk::Credit => self.available_puts(*desk),
                Desk::Headroom => self.repayment_cap(*desk),
            },
        };
        self.pad_to(start + 8);
        terms
    }

    fn starting_week(&mut self, tape: &Tape) -> Row {
        let r = tape.play(0, &[]).expect("fixed loan has an opening week");
        let columns = Columns::new(self.width, r.candles.len());
        self.split(
            (Net, "STARTING WEEK".into()),
            (Net, "▼ Wick low   ◆ Close   X Sale".into()),
        );
        let plot = Plot {
            replay: &r,
            columns,
            scale: Scale::new(&r, None, 6, false),
            visible: r.candles.len(),
        };
        self.rows.extend(plot.trace(None));
        self.rows.push(columns.row("", |i, w| {
            vec![(Net, format!("{:^w$}", format!("D{}", i + 1)))]
        }));
        aligned(self.width, (Net, "SALE LINE".into()), (Net, sale_range(&r)))
    }

    fn premium_bars(&mut self, loans: &[Loan], low: i32, high: i32) -> Row {
        self.split(
            (Net, "PUT PREMIUM".into()),
            (Net, format!("FORECAST   ${low} – ${high}")),
        );
        let span = self.width - 20;
        let max = loans
            .iter()
            .map(|l| l.premium.micros())
            .max()
            .unwrap_or(0)
            .max(1);
        for loan in loans {
            self.space();
            let n = ((loan.premium.micros() * span as i64 + max / 2) / max) as usize;
            self.rows.push(vec![
                (Heading, format!("${:<7}", loan.strike)),
                (Up, "█".repeat(n)),
                (
                    Bright,
                    format!("{:>w$}", loan.premium.to_string(), w = self.width - 8 - n),
                ),
            ]);
        }
        aligned(
            self.width,
            (Net, "Strike".into()),
            (Net, format!("Premium for {} tokens", loans[0].tokens)),
        )
    }

    fn possible_bells(&mut self, loans: &[Loan], low: i32, high: i32) -> Row {
        self.split(
            (Net, "POSSIBLE BELLS".into()),
            (Net, "FINAL PRICE   ?".into()),
        );
        let mut branch = Diagram::new(self.width, 7);
        let x = 18;
        branch.label(0, 3, Body, "DAY 7 ────────────┤");
        for y in [1, 2, 4] {
            branch.dot(x, y, Net, '│');
        }
        for (y, corner, ink, caption, price) in
            [(0, '┌', Up, "HIGH", high), (5, '└', Line, "LOW", low)]
        {
            branch.label(
                x,
                y,
                ink,
                &format!("{corner}{}◆", "─".repeat(self.width - 38)),
            );
            let price = format!("{caption}   ${price}");
            branch.label(self.width - price.len(), y, Heading, &price);
        }
        self.rows.extend(branch.rows());
        vec![(Net, strikes(loans.iter().copied()))]
    }

    fn ask_preview(&mut self, desk: Desk) -> Row {
        let market = desk.bid_market().expect("a bidding desk opens an auction");
        let loan = market.loan;
        self.split(
            (Net, "ASK PER TOKEN".into()),
            (Net, format!("ONE LOT   /   {} TOKENS", loan.tokens)),
        );
        self.ask_steps(market, 6);
        // A principal loss excludes interest. The surplus goal instead requires
        // the vault to have recovered both principal and interest.
        let target = if desk == Desk::Storm {
            format!("Principal {}", usd(loan.principal))
        } else {
            format!("Due {}", usd(loan.due()))
        };
        aligned(
            self.width,
            (Body, format!("Paid put {}", usd(market.put))),
            (Heading, target),
        )
    }

    pub(super) fn ask_steps(&mut self, market: floor_engine::auction::Auction, steps: usize) {
        let duration = market.curve.seconds();
        let mut curve = Diagram::new(self.width, steps);
        let x = |i| 6 + i * (self.width - 8) / steps;
        for i in 0..steps {
            let from = if i == 0 { '◆' } else { '└' };
            let to = if i + 1 == steps { '◆' } else { '┐' };
            let segment = format!("{from}{}{to}", "─".repeat(x(i + 1) - x(i) - 1));
            curve.label(
                x(i),
                i,
                if i + 1 == steps { Heading } else { Line },
                &segment,
            );
        }
        curve.label(0, 0, Heading, &market.unit_ask(0).to_string());
        curve.label(
            0,
            steps - 1,
            Heading,
            &market.unit_ask(duration).to_string(),
        );
        self.rows.extend(curve.rows());
        self.split(
            (Net, "      00:00".into()),
            (Net, format!("{}:00", duration / 60)),
        );
    }

    fn repay_or_default(&mut self, desk: Desk) -> Row {
        self.split(
            (Net, "EXPIRY".into()),
            (Net, format!("{} TOKENS", desk.loan().tokens)),
        );
        self.line(Up, "        ┌──── REPAY ─────────────── Keep tokens");
        self.line(Net, "        │");
        self.line(Heading, "6 HOURS ┤");
        self.line(Net, "        │");
        self.line(Line, "        └──── DEFAULT ───┬───────── Walk away");
        self.line(Line, "                         │");
        self.line(Bright, "                         └───────── Bid to rebuy");
        vec![]
    }

    fn available_puts(&mut self, desk: Desk) -> Row {
        self.split(
            (Net, "LOAN REQUESTS".into()),
            (
                Net,
                format!("PUTS AVAILABLE   /   {} NEEDED", desk.loan().tokens),
            ),
        );
        for choice in desk.choices() {
            let Choice::Fund { loan, available } = choice else {
                unreachable!()
            };
            self.space();
            let span = self.width - 20;
            let n = (span * available as usize + loan.tokens as usize / 2) / loan.tokens as usize;
            self.rows.push(vec![
                (Heading, format!("{:<10}", usd(loan.principal))),
                (Up, "█".repeat(n)),
                (Dim, "░".repeat(span - n)),
                (
                    Bright,
                    format!("{:>10}", format!("{available} / {}", loan.tokens)),
                ),
            ]);
        }
        aligned(
            self.width,
            (Net, "DUTCH AUCTION".into()),
            (Net, format!("{} HOURS", Curve::Protocol.seconds() / 3600)),
        )
    }

    fn repayment_cap(&mut self, desk: Desk) -> Row {
        let loans = desk.choices().into_iter().map(|choice| match choice {
            Choice::Borrow { loan, .. } => loan,
            _ => unreachable!(),
        });
        self.split(
            (Net, format!("{} TOKENS  ×  STRIKE", desk.loan().tokens)),
            (Net, "LOAN LIMIT".into()),
        );
        self.space();
        let buffer = (self.width + 10) / 20;
        self.rows.push(vec![
            (Up, "█".repeat(self.width - buffer)),
            (Line, "▓".repeat(buffer)),
        ]);
        self.split(
            (Heading, "95% REPAYMENT CAP".into()),
            (Line, "5% BUFFER".into()),
        );
        self.space();
        self.line(Body, "Principal + interest cannot exceed the cap.");
        self.space();
        self.line(Net, strikes(loans));
        vec![]
    }
}

//! Quote and recovery panels use engine values exclusively. In particular, a
//! quotation never receives an expiry price, and an unsold lot has no receipt bars.
use super::{Ink, Ink::*, Row, Sheet};
use floor_engine::{
    Choice, Clearing, Loan, Money,
    auction::{Auction, Bid},
};

pub(super) fn lot_digits(lot: &str, i: usize) -> String {
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    lot.bytes()
        .map(|digit| {
            let mask = DIGITS[(digit - b'0') as usize][i];
            [4, 2, 1]
                .into_iter()
                .map(|bit| if bit & mask != 0 { '█' } else { ' ' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Sheet {
    /// Reserve room for the objective and controls first. This panel is supplemental
    /// on a short terminal. V still exposes the full loan details.
    pub(super) fn quote_panel(&mut self, loan: Loan, room: usize) {
        if room < 6 {
            return;
        }
        let amount = |ink: Ink, name: &str, value: Money, note: &str| -> Row {
            vec![
                (ink, format!("{name:<18}{:>12}", value.to_string())),
                (Dim, format!("   {note}")),
            ]
        };
        let face = Money::dollars(loan.tokens * loan.strike);
        let mut lines = vec![
            amount(Body, "Floor value", face, "tokens x strike"),
            amount(Body, "Repayment cap", loan.ceiling(), "after 5% buffer"),
        ];
        if room >= 8 {
            lines.push(amount(Body, "Principal", loan.principal, "amount borrowed"));
            lines.push(amount(
                Body,
                "Interest",
                loan.interest(7),
                "7 days at 10% APR",
            ));
        }
        lines.push(amount(
            Heading,
            "DUE AT EXPIRY",
            loan.due(),
            "principal + interest",
        ));
        lines.push(amount(
            Win,
            "CASH TODAY",
            loan.cash(),
            "principal - premium",
        ));
        self.panel(
            &format!("${} STRIKE  /  {} TOKENS", loan.strike, loan.tokens),
            lines,
        );
    }

    /// Separate permission to fund (every put must be available) from the
    /// subsequent default scenario, when a put can still settle too late.
    pub(super) fn credit_timeline(&mut self, loan: Loan, available: i32, room: usize) {
        let bar = self.width - 35;
        let filled = bar * available as usize / loan.tokens as usize;
        self.gap();
        self.rows.push(vec![
            (
                Heading,
                format!("PUTS   {available:>3} / {}   ", loan.tokens),
            ),
            (Up, "█".repeat(filled)),
            (Ghost, "░".repeat(bar - filled)),
            (Body, format!("   Due {}", loan.due())),
        ]);
        if room >= 10 {
            self.space();
        }
        let step = |time: &str, action: &str| {
            vec![(Heading, format!("{time:<12}")), (Body, action.into())]
        };
        self.panel(
            "IF FUNDED   /   TIME FROM EXPIRY",
            vec![
                step("Expiry", "The borrower owes principal + interest."),
                step("+6h", "Grace ends. The borrower defaults."),
                step("Past +24h", "Put unpaid. Dutch auction uses the strike."),
                step("+30h", "Lot sells. The vault has only the sale cash."),
                step("Later", "A late put covers any remaining claim first."),
            ],
        );
        if room >= 12 {
            self.para(
                Net,
                "Compare the cash available at sale with the full amount due.",
            );
        }
    }

    /// Paying in grace precludes an auction. Keep the two branches separate
    /// so the borrower never sees a falling ask attached to a repayment.
    fn repayment(&mut self, market: Auction, room: usize) {
        let loan = market.loan;
        if room >= 10 {
            self.space();
        }
        self.panel(
            "REPAY IN GRACE   /   KEEP THE TOKENS",
            vec![
                vec![(Body, format!("Pay the full bill      {} now", loan.due()))],
                vec![(Body, format!("Claim the paid put     {} back", market.put))],
                vec![(
                    Heading,
                    format!("Net outlay             {}", loan.due() - market.put),
                )],
            ],
        );
        if room >= 10 {
            self.space();
        }
        self.rule("ONLY AFTER DEFAULT   /   DUTCH AUCTION");
        self.line(Body, "The ask drops from $63 to $30 over 55 min.");
        self.line(Body, "Bid to buy the lot back or walk away without tokens.");
    }

    /// The curve samples the same whole-lot ask used by waiting buyers.
    /// The diamond marks when this bid alone could fill. A competing bidder
    /// can still get there first, so the preview never declares a winner.
    pub(super) fn auction_chart(&mut self, market: Auction, choice: Choice, room: usize) {
        let duration = market.curve.seconds();
        let bottom = market.ask(duration).micros();
        let top = market.ask(0).micros();
        let height = room.saturating_sub(2).clamp(3, 10);
        let width = self.width - 9;
        let y = |v: i64| ((v - bottom) * (2 * height as i64 - 1) / (top - bottom)) as usize;
        let hit = match choice {
            Choice::Limit(limit) => market.clear(&[Bid { arrival: 0, limit }]),
            _ => None,
        };
        let status = match choice {
            Choice::Repay => return self.repayment(market, room),
            Choice::Walk => "No bid   /   Rival can take the lot".into(),
            Choice::Limit(limit) => {
                let when = hit.map_or_else(
                    || "Below minimum".into(),
                    |s| format!("◆ Minute {}", s.seconds / 60),
                );
                format!("Your limit  ${limit}    {when}")
            }
            _ => unreachable!("only bidding desks have a price descent"),
        };
        self.split((Selected, " DUTCH AUCTION ".into()), (Bright, status));
        let target = hit.map(|s| {
            let at = (s.seconds * (width - 1) as i64 + duration / 2) / duration;
            (at as usize, y(s.price.micros()) / 2)
        });
        let path: Vec<_> = (0..width)
            .map(|column| {
                let t = duration * column as i64 / (width - 1) as i64;
                y(market.ask(t).micros())
            })
            .collect();
        for row in (0..height).rev() {
            let at_limit = target.is_some_and(|(_, r)| r == row);
            let name = match choice {
                Choice::Limit(limit) if at_limit => format!("${limit}"),
                _ if row == 0 => "$30".into(),
                _ if row == height - 1 => "$63".into(),
                _ => String::new(),
            };
            let mut cells = vec![(if at_limit { Heading } else { Dim }, format!("{name:<6}│ "))];
            for (i, &band) in path.iter().enumerate() {
                let (ink, text) = if target == Some((i, row)) {
                    (Selected, "◆")
                } else if band / 2 == row {
                    (Line, if band % 2 == 1 { "▀" } else { "▄" })
                } else if at_limit {
                    (Net, "┄")
                } else {
                    (Dim, " ")
                };
                if let Some((prev, s)) = cells.last_mut()
                    && *prev == ink
                {
                    s.push_str(text);
                } else {
                    cells.push((ink, text.to_owned()));
                }
            }
            self.rows.push(cells);
        }
        self.split(
            (Body, "        0 min  /  $63 start".into()),
            (Body, "$30 minimum  /  55 min".into()),
        );
    }

    /// Keep every alternative in view while the big digits track the full lot.
    /// The five-row display fits beside the five limit keys, even at 64 columns.
    pub(super) fn lot_limits(
        &mut self,
        choices: &[floor_engine::Choice],
        selection: usize,
        tokens: i32,
        limit: i32,
    ) {
        let lot = (limit * tokens).to_string();
        self.line(Dim, "LOT LIMIT, USD       STANDING BID   /   PER TOKEN");
        for (i, option) in choices.iter().enumerate() {
            let floor_engine::Choice::Limit(value) = option else {
                continue;
            };
            let digits = lot_digits(&lot, i);
            let marker = if i == selection { ">" } else { " " };
            let bid = format!(" {marker}  [{}]  ${value:<5} x  {tokens} tokens", i + 1);
            self.rows.push(vec![
                (Bright, format!("{digits:<20}")),
                (
                    if i == selection { Selected } else { Body },
                    format!("{bid:<width$}", width = self.width - 20),
                ),
            ]);
        }
    }

    /// All bars share one denominator, even when proceeds exceed repayment.
    /// A zero paid put at resolution must remain zero in this view after late cash.
    pub(super) fn recovery_panel(&mut self, clearing: Clearing, room: usize) {
        if room < 9 {
            for line in clearing.cash_lines() {
                self.para(Body, &line);
            }
            return;
        }
        let Clearing { market, sale } = clearing;
        let due = market.loan.due();
        let gross = market.put + sale.price;
        let max = due.max(gross).micros();
        let width = (self.width - 34) as i64;
        let bar = |label: &str, amount: Money, ink: Ink, symbol: &str| -> Row {
            let size = ((amount.micros() * width + max / 2) / max) as usize;
            vec![
                (Body, format!("{label:<15}")),
                (Heading, format!("{:>11}   ", amount.to_string())),
                (ink, symbol.repeat(size)),
            ]
        };
        let mut lines = vec![
            bar("Owed to vault", due, Dim, "█"),
            bar("1 Put received", market.put, Line, "█"),
            bar("2 Lot sale", sale.price, Body, "▒"),
            bar("= Proceeds", gross, Bright, "█"),
        ];
        let recovery = market.resolve(sale);
        if room >= 11 {
            lines.insert(
                3,
                vec![(
                    Dim,
                    format!(
                        "  {} tokens x {} each",
                        market.loan.tokens,
                        clearing.unit_price()
                    ),
                )],
            );
            lines.push(vec![]);
        }
        let gap = |label: &str, amount: Money, detail: String| {
            vec![
                (Body, format!("{label:<17}")),
                (
                    if amount > Money::ZERO { Alert } else { Heading },
                    format!("{:>9}", amount.to_string()),
                ),
                (Dim, format!("   {detail}")),
            ]
        };
        lines.push(vec![
            (Dim, "Vault receives ".into()),
            (Heading, format!("{:>11}", recovery.vault.to_string())),
        ]);
        lines.push(gap(
            "Principal lost",
            recovery.principal_loss,
            format!("Surplus {}", recovery.surplus),
        ));
        lines.push(gap(
            "Missed interest",
            recovery.missed_interest,
            format!(
                "Paid {}",
                market.loan.interest(7) - recovery.missed_interest
            ),
        ));
        self.panel(
            &format!(
                "RECOVERY AT SALE  /  MINUTE {} OF {}",
                sale.seconds / 60,
                market.curve.seconds() / 60
            ),
            lines,
        );
    }
}

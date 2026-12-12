//! Funding and sizing are different decisions. Keep each choice beside the
//! constraint it changes, without ranking unsubmitted offers.
use super::*;

impl Sheet {
    pub(super) fn decision(&mut self, app: &App, desk: Desk, index: usize) {
        let options = desk.choices();
        let credit = desk == Desk::Credit;
        let (role, goal, action) = if credit {
            (
                "LENDER",
                "Fund a loan the auction alone can repay in full.",
                "fund",
            )
        } else {
            (
                "BORROWER",
                "Take at least $8,250 today. Minimize financing cost at expiry.",
                "borrow",
            )
        };
        self.caption(
            "YOUR DECISION",
            board_name(app),
            format!("{role}   /   INSIDE FLOOR"),
        );
        let mut lead = badge("GOAL", goal, Bright);
        let tail = "100 TOKENS   /   7 DAYS   /   10% APR";
        lead.push((Net, format!("{tail:>w$}", w = self.width - 8 - goal.len())));
        self.spread(Some(lead), |l, r| {
            if credit {
                l.section("FUND ONE REQUEST", "$90 STRIKE   /   $125 PREMIUM");
                l.space();
                l.line(Net, "       PRINCIPAL    INTEREST    DUE          PUTS");
            } else {
                l.section("CHOOSE A STRIKE", "FORECAST   $82 – $99");
                l.space();
                l.line(
                    Net,
                    "       STRIKE   SCREEN   FULL   PRINCIPAL   CASH TODAY",
                );
            }
            for (i, &choice) in options.iter().enumerate() {
                let row = match choice {
                    Choice::Fund { loan, available } => format!(
                        "{:<13}{:<12}{:<13}{available}/{}",
                        usd(loan.principal),
                        usd(loan.interest(DAYS)),
                        usd(loan.due()),
                        loan.tokens
                    ),
                    Choice::Borrow { loan, screen } => format!(
                        "${:<8}{:<9}{:<7}{:<12}{}",
                        loan.strike,
                        usd(screen),
                        usd(loan.premium),
                        usd(loan.principal),
                        usd(loan.cash())
                    ),
                    _ => unreachable!("only lending and sizing use this table"),
                };
                let cursor = if i == index { "▸" } else { " " };
                l.line(
                    if i == index { Selected } else { Heading },
                    format!(" {cursor} {}   {row:<w$}", i + 1, w = l.width - 7),
                );
                l.space();
            }
            l.separator();
            l.space();
            match options[index] {
                Choice::Fund { loan, available } => {
                    l.coverage(loan, available);
                    r.section("IF FUNDED", "TIME FROM EXPIRY");
                    r.space();
                    r.credit_events(loan);
                }
                Choice::Borrow { loan, screen } => {
                    let max = options
                        .iter()
                        .filter_map(|c| {
                            if let Choice::Borrow { loan, .. } = c {
                                Some(loan.premium)
                            } else {
                                None
                            }
                        })
                        .max()
                        .unwrap();
                    l.section(
                        "PUT PREMIUM",
                        format!("FULL SIZE   /   {} PUTS", loan.tokens),
                    );
                    for (label, price, ink) in
                        [("Screen", screen, Dim), ("Full size", loan.premium, Up)]
                    {
                        l.space();
                        let cells = (((l.width - 22) as i64 * price.micros() + max.micros() / 2)
                            / max.micros())
                        .max(1) as usize;
                        let n = l.width - 12 - cells;
                        l.rows.push(vec![
                            (Heading, format!("{label:<12}")),
                            (ink, "█".repeat(cells)),
                            (Bright, format!("{:>n$}", usd(price))),
                        ]);
                    }
                    r.section("MAXIMUM LOAN", format!("${} STRIKE", loan.strike));
                    r.space();
                    r.cap(loan);
                    r.space();
                    r.amount("Repayment cap", usd(loan.ceiling()));
                    r.amount("− Interest for 7 days", usd(loan.interest(DAYS)));
                    r.total("PRINCIPAL", usd(loan.principal), Bright);
                    r.space();
                    r.separator();
                    r.space();
                    r.amount("− Full premium", usd(loan.premium));
                    r.space();
                    r.total("CASH TODAY", usd(loan.cash()), Win);
                }
                _ => unreachable!(),
            }
        });
        if credit {
            self.line(
                Heading,
                "The vault needs all 100 puts at funding and enough sale cash to \
                 cover principal plus interest.",
            );
        } else {
            self.end_note(
                "The screen prices a small trade. Cash today uses the premium for all 100 puts.",
                "EXPIRY   ?",
            );
        }
        self.controls =
            format!("[1–3] or [↑↓] select    [ENTER] {action}    [H] hint    [V] loan desk");
    }

    pub(super) fn coverage(&mut self, loan: Loan, available: i32) {
        self.total(
            "PUTS AVAILABLE",
            format!("{available} / {}", loan.tokens),
            Bright,
        );
        self.space();
        let used =
            (self.width * available as usize + loan.tokens as usize / 2) / loan.tokens as usize;
        self.meter(used, Up, Dim);
        self.space();
        let missing = loan.tokens - available;
        self.total(
            "Required   1 put per token",
            format!("{missing} missing"),
            if missing > 0 { Alert } else { Win },
        );
    }

    pub(super) fn cap(&mut self, loan: Loan) {
        let value = Money::dollars(loan.tokens * loan.strike);
        self.cap_bar(value, loan.ceiling());
    }

    pub(super) fn cap_bar(&mut self, value: Money, ceiling: Money) {
        self.amount("Strike value", usd(value));
        self.space();
        let held = value - ceiling;
        let cells = share(self.width, held, value);
        self.rows.push(vec![
            (Up, "█".repeat(self.width - cells)),
            (Line, "▓".repeat(cells)),
        ]);
        self.total("95% REPAYMENT CAP", "5% BUFFER", Line);
        self.split((Win, usd(ceiling)), (Heading, usd(held)));
    }

    pub(super) fn credit_events(&mut self, loan: Loan) {
        self.events(&[
            (
                "EXPIRY",
                &format!("Borrower owes {}", dollars(loan.due())),
                "The put has yet to pay.",
            ),
            ("+6h", "Grace ends", "The borrower defaults."),
            (
                "Past +24h",
                "Dutch auction opens",
                "The strike sets the starting reference. A buyer waits at $45.",
            ),
            (
                "~ +30h",
                "The lot sells",
                "Only sale cash is available then. The put is still unpaid.",
            ),
        ]);
    }

    pub(super) fn events(&mut self, items: &[(&str, &str, &str)]) {
        for (i, (when, title, detail)) in items.iter().enumerate() {
            let last = i + 1 == items.len();
            self.rows.push(vec![
                (Net, format!("{when:<11}")),
                (Up, "◆   ".into()),
                (if last { Win } else { Heading }, (*title).into()),
            ]);
            let mut lines = Sheet {
                width: self.width - 15,
                ..Sheet::default()
            };
            lines.para(Body, detail);
            if !last {
                lines.pad_to(3);
            }
            for mut row in lines.rows {
                row.insert(
                    0,
                    (
                        Dim,
                        if last {
                            "               "
                        } else {
                            "           │   "
                        }
                        .into(),
                    ),
                );
                self.rows.push(row);
            }
        }
    }
}

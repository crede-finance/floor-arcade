//! Funding and sizing are different decisions. Keep each choice beside the
//! constraint it changes, without ranking unsubmitted offers.
use super::*;
impl Sheet {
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
        let (status, ink) = if missing > 0 {
            (format!("{missing} missing"), Alert)
        } else {
            ("Fully covered".into(), Win)
        };
        self.total("Required   1 put per token", status, ink);
    }

    pub(super) fn cap(&mut self, loan: Loan) {
        let value = Money::dollars(loan.tokens * loan.strike);
        self.cap_bar(value, loan.ceiling());
    }

    pub(super) fn cap_bar(&mut self, value: Money, ceiling: Money) {
        self.amount("Put strike value", usd(value));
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

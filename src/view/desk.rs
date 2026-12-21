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

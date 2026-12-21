use super::{Ink, Ink::*, Row, Sheet, usd};
use floor_engine::{Loan, Money};
impl Sheet {
    /// Reserve room for the objective and controls first. This panel is supplemental
    /// on a short terminal. V still exposes the full loan details.
    pub(super) fn quote_panel(&mut self, loan: Loan, room: usize) {
        if room < 6 {
            return;
        }
        let amount = |ink: Ink, name: &str, value: Money, note: &str| -> Row {
            vec![
                (ink, format!("{name:<18}{:>12}", usd(value))),
                (Dim, format!("   {note}")),
            ]
        };
        let face = Money::dollars(loan.tokens * loan.strike);
        let mut lines = vec![
            amount(Body, "Floor value", face, "tokens x put strike"),
            amount(Body, "Repayment cap", loan.ceiling(), "after 5% buffer"),
        ];
        if room >= 8 {
            lines.push(amount(
                Body,
                "Amount borrowed",
                loan.principal,
                "before put cost",
            ));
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
            "loan + interest",
        ));
        lines.push(amount(Win, "CASH TODAY", loan.cash(), "loan - put cost"));
        self.panel(
            &format!("${} PUT STRIKE  /  {} TOKENS", loan.strike, loan.tokens),
            lines,
        );
    }
}

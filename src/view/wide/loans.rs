//! The desk is a read-only view of the current selection. Quotes expose
//! public ranges only. The actual put and cost belong to a settled replay.
use super::*;
use floor_engine::{Outlook, auction::Bid};

impl Sheet {
    pub(super) fn loan_desk(&mut self, app: &App) {
        let board = &app.round.board;
        let done = matches!(app.round.phase, Phase::Result(_));
        self.controls = "[ENTER] return    [?] field guide".into();
        let note = match (&board.puzzle, &app.round.phase) {
            (Puzzle::Path(tape), Phase::Choose(i)) => {
                self.caption(
                    "LOAN DESK",
                    board_name(app),
                    format!("QUOTE {}   /   BEFORE LOCK   /   SIMULATED USDC", i + 1),
                );
                let loan = tape.loans[*i];
                let outlook = tape
                    .outlook()
                    .expect("a multi-strike board publishes its outlook");
                self.spread(None, |l, r| {
                    l.funding(loan);
                    r.strike_terms(
                        loan,
                        outlook,
                        matches!(tape.goal, floor_engine::Goal::Cover { .. }),
                    )
                });
                "The loan desk follows the highlighted quote."
            }
            (Puzzle::Path(_), Phase::Arrange(_) | Phase::Result(_)) => {
                let week = app.bill_week().expect("a draft or submitted week");
                let replay = week.as_ref();
                let drill = board.level == Level::Practice;
                let stage = if done { "AFTER REPLAY" } else { "CURRENT PLAN" };
                self.caption(
                    "LOAN DESK",
                    board_name(app),
                    format!("{stage}   /   SIMULATED USDC"),
                );
                let day = app.bill_day.unwrap_or_else(|| app.focused_day(replay));
                self.spread(None, |l, r| {
                    l.prices(replay, day, done);
                    r.floor_bill(replay.loan, (done && !drill).then_some(replay), drill);
                });
                self.controls = "[↑↓] inspect day    [ENTER] return    [?] field guide".into();
                if drill {
                    "This three-day drill ends before repayment on day seven."
                } else if done {
                    "Price moves after a sale are separate from financing cost."
                } else {
                    "Sale line = accrued debt ÷ (80% × 50 tokens)."
                }
            }
            (Puzzle::Decision(desk), Phase::Choose(i)) => {
                let choice = desk.choices()[*i];
                let loan = match choice {
                    Choice::Borrow { loan, .. } | Choice::Fund { loan, .. } => loan,
                    Choice::Limit(_) | Choice::Walk | Choice::Repay => desk.loan(),
                };
                let stage = match choice {
                    Choice::Borrow { .. } | Choice::Fund { .. } => "QUOTE",
                    Choice::Repay | Choice::Walk => "IN GRACE",
                    Choice::Limit(_) if *desk == Desk::BuyBack => "IF YOU DEFAULT",
                    Choice::Limit(_) => "DEFAULT",
                };
                self.caption(
                    "LOAN DESK",
                    board_name(app),
                    format!("{stage}   /   SIMULATED USDC"),
                );
                self.spread(None, |l, r| {
                    l.funding(loan);
                    r.desk_terms(*desk, choice);
                });
                if desk.bid_market().is_some() {
                    "Any loss of principal excludes unpaid interest."
                } else {
                    "The 5% buffer applies to principal plus interest."
                }
            }
            (Puzzle::Decision(desk), Phase::Result(Receipt::Decision(report))) => {
                self.desk_receipt(app, *desk, report, true);
                return;
            }
            (Puzzle::Decision(_), _) => unreachable!("a desk has no price path"),
        };
        self.split((Net, note.into()), (Net, FLOOR.into()));
    }

    fn prices(&mut self, replay: &Replay, day: usize, done: bool) {
        self.section("MODEL MARGIN", "80% LOAN-TO-VALUE");
        self.space();
        self.line(
            Net,
            "   DAY    OPEN     LOW    CLOSE    SALE LINE    STATUS",
        );
        for (i, c) in replay.candles.iter().enumerate() {
            let (ink, status) = match replay.sale {
                Some(s) if i == s => (Alert, if done { "X SOLD" } else { "X SALE" }),
                Some(s) if i > s => (Dim, "OUT"),
                _ => (Body, "HELD"),
            };
            let marker = if i == day { "▸" } else { " " };
            let text = format!(
                " {marker} D{:<6}${:<8}${:<6}${:<8}{:<13}{status}",
                i + 1,
                c.open,
                c.low,
                c.close,
                c.line.to_string()
            );
            self.line(
                if i == day { Selected } else { ink },
                format!("{text:<width$}", width = self.width),
            );
        }
        let c = replay.candles[day];
        let sold = replay.sale == Some(day);
        let label = match replay.sale {
            Some(s) if s == day => {
                if done {
                    "FIRST SALE"
                } else {
                    "WOULD SELL"
                }
            }
            Some(s) if s < day => "AFTER SALE",
            _ => "HELD",
        };
        self.separator();
        self.total(
            &format!("DAY {}   /   {label}", day + 1),
            super::super::charts::clearance(c.clearance()),
            if sold {
                Alert
            } else if c.clearance() <= Money::ZERO {
                Net
            } else {
                Win
            },
        );
        self.space();
        // Keep the chart legible even with the table and both headings on a
        // 24-row terminal. Practice can use the space of the four absent days.
        let h = (self.height.saturating_sub(self.rows.len())).max(6);
        self.rows.extend(plot::day_chart(c, sold, self.width, h));
    }

    fn floor_bill(&mut self, loan: Loan, receipt: Option<&Replay>, drill: bool) {
        let interest = loan.interest(DAYS);
        let gross = interest + loan.premium;
        self.section(
            "FLOOR LOAN",
            format!("{} TOKENS   /   7 DAYS   /   10% APR", loan.tokens),
        );
        self.space();
        self.amount("Principal", dollars(loan.principal));
        self.amount(
            format!("− Put premium   /   ${} strike", loan.strike),
            dollars(loan.premium),
        );
        self.total("CASH TODAY", dollars(loan.cash()), Bright);
        self.separator();
        self.amount("Interest for 7 days", dollars(interest));
        self.total("PRINCIPAL + INTEREST", dollars(loan.due()), Heading);
        self.split(
            (Net, "95% repayment cap".into()),
            (Net, dollars(loan.ceiling())),
        );
        self.space();
        self.separator();
        if let Some(r) = receipt {
            let days = r.sale.map_or(r.candles.len(), |i| i + 1);
            self.section("FINANCING COST", format!("EXPIRY   ${}", r.price));
            self.space();
            self.amount(
                format!("Margin   /   {days} days of interest"),
                dollars(r.margin_interest()),
            );
            self.amount("Floor    /   interest + premium", dollars(gross));
            let payout = loan.payout(r.price);
            let formula = if payout > Money::ZERO {
                format!("{} × (${} − ${})", loan.tokens, loan.strike, r.price)
            } else {
                "at or above strike".into()
            };
            self.amount(format!("         − put   {formula}"), dollars(payout));
            self.total("FLOOR FINANCING COST", dollars(r.cost()), Win);
            self.space();
            match r.missed_move() {
                Some(delta) if delta < Money::ZERO => self.total(
                    "Decline avoided after sale",
                    dollars(Money::ZERO - delta),
                    Win,
                ),
                Some(delta) => self.total("Rebound missed after sale", dollars(delta), Alert),
                None => self.line(Net, "Both loans reached expiry with all tokens."),
            }
        } else {
            self.section("AT EXPIRY", "IF REPAID IN FULL");
            self.space();
            self.amount("Interest + premium", dollars(gross));
            self.amount(
                "− Put payout",
                format!("{} × gap below ${}", loan.tokens, loan.strike),
            );
            self.total(
                "FLOOR FINANCING COST",
                format!("{} − payout", dollars(gross)),
                Bright,
            );
            self.space();
            let explanation = if drill {
                "Practice ends on day three. These terms show what a full week would cost."
            } else {
                "Reordering the days can change the sale. Floor keeps the same bill in any order."
            };
            self.para(Win, explanation);
        }
    }

    fn funding(&mut self, loan: Loan) {
        self.section("AT FUNDING", "10% APR   /   7 DAYS");
        self.space();
        self.amount("Principal", dollars(loan.principal));
        self.amount("− Full put premium", dollars(loan.premium));
        self.total("CASH TODAY", dollars(loan.cash()), Bright);
        self.space();
        self.separator();
        self.space();
        self.section("AT EXPIRY", format!("${} STRIKE", loan.strike));
        self.space();
        self.amount("Principal", dollars(loan.principal));
        self.amount("+ Interest", dollars(loan.interest(DAYS)));
        self.total("REPAYMENT DUE", dollars(loan.due()), Bright);
        self.space();
        self.separator();
        self.space();
        self.amount("95% of strike value", dollars(loan.ceiling()));
        self.space();
        self.line(Net, "The cap includes the entire week of interest.");
    }

    fn strike_terms(&mut self, loan: Loan, outlook: Outlook, same_cash: bool) {
        self.section(
            "WHAT THIS STRIKE CHANGES",
            format!("{} TOKENS", loan.tokens),
        );
        self.space();
        self.amount("Day 1 margin sale line", dollars(loan.sale_line(1)));
        self.amount("Day 7 margin sale line", dollars(loan.sale_line(DAYS)));
        self.space();
        let cash = if same_cash {
            "A higher premium means borrowing more to deliver the same $6,250. That lifts the sale line."
        } else {
            "Principal stays fixed. A larger premium reduces your cash today."
        };
        self.para(Net, cash);
        self.space();
        self.separator();
        self.space();
        let (kind, low, high) = match outlook {
            Outlook::Forecast { low, high } => ("FORECAST", low, high),
            Outlook::Bell { low, high } => ("POSSIBLE BELLS", low, high),
        };
        self.section("PUT PAYOUT", format!("{kind}   ${low} – ${high}"));
        self.space();
        for price in [low, high] {
            self.amount(
                format!("If the token ends at ${price}"),
                dollars(loan.payout(price)),
            );
        }
        self.space();
        self.total(
            "Financing cost",
            format!("{} − payout", dollars(loan.interest(DAYS) + loan.premium)),
            Bright,
        );
        self.space();
        self.para(
            Net,
            "Only the possible prices are public. Lock a strike to see the week.",
        );
    }

    fn desk_terms(&mut self, desk: Desk, choice: Choice) {
        match choice {
            Choice::Fund { loan, available } => {
                self.coverage(loan, available);
                self.space();
                self.separator();
                self.space();
                self.events(&[
                    ("+6h", "Grace ends", "The borrower defaults."),
                    (
                        "Past +24h",
                        "Dutch auction opens",
                        "The put is still unpaid.",
                    ),
                    ("~ +30h", "Lot sells", "Only the sale cash is available."),
                ]);
            }
            Choice::Borrow { loan, screen } => {
                self.section("FULL POSITION", format!("{} PUTS", loan.tokens));
                self.space();
                self.amount("Small trade quote", usd(screen));
                self.amount("Full premium", usd(loan.premium));
                self.space();
                self.cap(loan);
                self.space();
                self.para(
                    Net,
                    "Use the full premium to work out cash today. A higher strike can \
                     increase both the cap and the price of protection.",
                );
            }
            Choice::Limit(limit) => {
                let market = desk.bid_market().unwrap();
                let loan = market.loan;
                self.section(
                    if desk == Desk::BuyBack {
                        "IF YOU DEFAULT"
                    } else {
                        "AFTER DEFAULT"
                    },
                    "DUTCH AUCTION",
                );
                self.space();
                self.amount(
                    format!("Put settled at ${}", market.reference),
                    format!(
                        "{} × (${} − ${})",
                        loan.tokens, loan.strike, market.reference
                    ),
                );
                self.total("Paid put held by the market", dollars(market.put), Bright);
                self.space();
                self.line(Win, "The vault receives this cash only after a sale.");
                self.separator();
                self.space();
                self.section("ONE LOT   /   100 TOKENS", format!("${limit} LIMIT"));
                self.space();
                self.amount(
                    "Maximum payment",
                    dollars(Money::dollars(limit * loan.tokens)),
                );
                let time = market.clear(&[Bid { arrival: 0, limit }]).map_or_else(
                    || "Below minimum".into(),
                    |s| super::super::bidding::clock(s.seconds),
                );
                self.amount("First affordable ask", time);
                self.space();
                self.line(Net, "A rival can still take the lot first.");
                self.separator();
                self.space();
                self.section("PAYMENT ORDER", "AFTER SALE");
                self.space();
                self.line(Win, "Principal  →  interest  →  borrower surplus");
            }
            Choice::Walk | Choice::Repay => {
                let market = desk.bid_market().unwrap();
                self.section("BORROWER", "6 HOURS OF GRACE");
                self.space();
                self.amount("Due up front", dollars(market.loan.due()));
                self.amount("− Put after repayment", dollars(market.put));
                self.total(
                    "NET OUTLAY",
                    dollars(market.loan.due() - market.put),
                    Bright,
                );
                self.space();
                self.separator();
                self.space();
                self.section("IF YOU DEFAULT", "DUTCH AUCTION");
                self.space();
                self.para(
                    Body,
                    "The highest eligible bid can take the entire lot. If you walk \
                     away, another buyer may take your tokens.",
                );
                self.space();
                self.para(
                    Net,
                    "Once the lot sells, any surplus after principal and interest goes \
                     to the borrower.",
                );
            }
        }
    }
}

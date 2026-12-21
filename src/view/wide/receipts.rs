//! Settlement receipts show the auction cash and the borrower's or vault's
//! economic result separately. Use the submitted outcome, never the first
//! quote, a newly selected bid or a rounded number parsed from a caption.
use super::*;
use floor_engine::{
    Clearing, DeskOutcome, Report,
    auction::{Auction, Recovery},
};

impl Sheet {
    pub(super) fn desk_receipt(&mut self, app: &App, desk: Desk, report: &Report) {
        use DeskOutcome::*;
        let stage = match report.outcome {
            Listed { .. } => "DUTCH AUCTION   /   STILL LISTED",
            Sold(_) => "DUTCH AUCTION   /   SIMULATED USDC",
            Rebuy { .. } => "AFTER DEFAULT",
            Repaid { .. } => "REPAID IN GRACE",
            Unfunded { .. } => "PUTS AVAILABLE",
            Funded { .. } => "LATE PUT   /   SIMULATED USDC",
            Borrowed { .. } => "AFTER EXPIRY",
        };
        self.caption("LOAN VIEW", board_name(app), stage);
        let loan = report.loan();
        let label = if matches!(report.outcome, Unfunded { .. }) {
            "REQUESTED"
        } else {
            funding_label(app)
        };
        let terms = format!(
            "Amount borrowed {}  Put cost {}  Cash {}  Put strike ${}  7 days at 10% APR",
            usd(loan.principal),
            usd(loan.premium),
            usd(loan.cash()),
            loan.strike
        );
        let lead = badge(label, terms, Heading);
        self.spread(Some(lead), |l, r| match report.outcome {
            Sold(c) => {
                l.sale_cash(c);
                r.loss_bridge(c, desk);
            }
            Rebuy { clearing, purchase } => {
                l.sale_cash(clearing);
                r.rebuy_cash(clearing, purchase);
            }
            Funded {
                clearing,
                late_put,
                late,
            } => {
                l.sale_cash(clearing);
                r.late_settlement(clearing, late_put, late);
            }
            Listed { market, limit } => {
                l.section("NO CLEARING PRICE", "ONE LOT   /   100 TOKENS");
                l.space();
                l.ask_steps(market, 7);
                l.space();
                l.separator();
                l.space();
                l.amount(
                    "Lowest ask",
                    format!("{} per token", usd(market.unit_ask(market.curve.seconds()))),
                );
                l.amount(
                    "Rival limit",
                    format!("${} per token", desk.rival_limit().unwrap()),
                );
                l.amount("Your limit", format!("${limit} per token"));
                r.pending(market);
            }
            Repaid { loan, put } => {
                l.section("YOUR DECISION", "6 HOURS OF GRACE");
                l.space();
                l.events(&[
                    (
                        "EXPIRY",
                        "The loan is due",
                        "Amount borrowed plus interest.",
                    ),
                    (
                        "IN GRACE",
                        "You repay the entire bill",
                        "You get your tokens back.",
                    ),
                    (
                        "AFTERWARD",
                        "Collect the put payment",
                        "The payment reduces what you spend.",
                    ),
                ]);
                l.pad_to(14);
                l.separator();
                l.space();
                l.total("TOKENS KEPT", "100 / 100", Win);
                r.repayment_cash(loan, put);
            }
            Unfunded { loan, available } => {
                l.section("TOO FEW PUTS", format!("{} REQUESTED", usd(loan.principal)));
                l.space();
                for i in 0..5 {
                    l.space();
                    let mut row: Row = (0..20)
                        .map(|j| {
                            if i * 20 + j < available {
                                (Up, "█ ".into())
                            } else {
                                (Dim, "░ ".into())
                            }
                        })
                        .collect();
                    row.push((
                        Net,
                        format!("{:>w$}", format!("{} puts", (i + 1) * 20), w = l.width - 40),
                    ));
                    l.rows.push(row);
                }
                l.space();
                l.separator();
                l.space();
                l.total(
                    &format!("{available} available"),
                    format!("{} missing", loan.tokens - available),
                    Alert,
                );
                r.section("BEFORE YOU LEND", format!("${} PUT STRIKE", loan.strike));
                r.space();
                r.events(&[
                    (
                        "01",
                        "All 100 puts required",
                        "The entire position needs protection.",
                    ),
                    (
                        "02",
                        "Partial fill",
                        "The request fails before the loan opens.",
                    ),
                    (
                        "03",
                        "No debt is created",
                        "There is no interest, default or auction.",
                    ),
                ]);
                r.pad_to(14);
                r.separator();
                r.space();
                r.total("AMOUNT BORROWED", "$0", Bright);
            }
            Borrowed {
                loan,
                finish,
                target,
            } => {
                l.section(
                    "WHEN YOU BORROWED",
                    format!("{} TOKENS   /   ${} PUT STRIKE", loan.tokens, loan.strike),
                );
                l.space();
                l.cap(loan);
                l.space();
                l.amount("Amount borrowed", dollars(loan.principal));
                l.amount("− Put cost", dollars(loan.premium));
                l.space();
                l.total("CASH TODAY", dollars(loan.cash()), Bright);
                l.space();
                l.separator();
                l.space();
                l.amount("Cash target", dollars(target));
                let diff = loan.cash() - target;
                if diff < Money::ZERO {
                    l.total("Shortfall", dollars(Money::ZERO - diff), Alert);
                } else {
                    l.total("Above target", dollars(diff), Win);
                }
                r.loan_cost(loan, finish);
            }
        });
        let note = match report.outcome {
            Unfunded { .. } => "These terms were quoted. No money changed hands.",
            Borrowed { .. } => "Loan cost = interest + put cost − put payout.",
            Repaid { .. } => "Repay to get the tokens back. Collect the put payment afterward.",
            Sold(_) | Rebuy { .. } | Funded { .. } | Listed { .. } => {
                "Loan loss excludes unpaid interest."
            }
        };
        self.split((Net, note.into()), (Net, FLOOR.into()));
        self.controls = "[ENTER] return    [?] field guide".into();
    }

    fn sale_cash(&mut self, c: Clearing) {
        let market = c.market;
        let loan = market.loan;
        let rec = market.resolve(c.sale);
        let time = c.sale.seconds;
        let when = if market.curve == floor_engine::auction::Curve::Protocol {
            "~ +30h FROM EXPIRY".to_string()
        } else {
            format!("{}m {:02}s INTO AUCTION", time / 60, time % 60)
        };
        self.section("WHEN THE LOT SOLD", when);
        self.space();
        self.amount(
            format!("{} tokens × {}", loan.tokens, usd(c.unit_price())),
            usd(c.sale.price),
        );
        self.amount("+ Put available at sale", usd(market.put));
        if rec.surplus > Money::ZERO {
            self.amount("− Borrower surplus", usd(rec.surplus));
        }
        self.separator();
        self.total("PAID TO THE LENDING VAULT", usd(rec.vault), Bright);
        self.space();
        let recovered = loan.principal - rec.principal_loss;
        self.meter(share(self.width, recovered, loan.principal), Up, Line);
        self.split((Net, "Loan repaid".into()), (Net, "Loan unpaid".into()));
        self.space();
        self.amount("Amount borrowed", usd(loan.principal));
        self.amount("− Loan repaid", usd(recovered));
        self.total(
            "LOAN LOSS",
            usd(rec.principal_loss),
            if rec.principal_loss > Money::ZERO {
                Alert
            } else {
                Win
            },
        );
        self.separator();
        self.amount("Missed interest", usd(rec.missed_interest));
        if rec.surplus == Money::ZERO {
            self.space();
            self.amount("Borrower surplus", usd(rec.surplus));
        }
    }

    fn loss_bridge(&mut self, c: Clearing, desk: Desk) {
        let market = c.market;
        let loan = market.loan;
        let rec = market.resolve(c.sale);
        let value = Money::dollars(market.reference * loan.tokens);
        let discount = value - c.sale.price;
        let strike = value + market.put;
        let cushion = strike - loan.principal;
        self.section("WHERE THE CASH WENT", format!("{} TOKENS", loan.tokens));
        self.space();
        self.amount(
            format!("Settlement value   {} × ${}", loan.tokens, market.reference),
            usd(value),
        );
        self.amount("− Lot sale", usd(c.sale.price));
        self.separator();
        if discount >= Money::ZERO {
            self.total("AUCTION DISCOUNT", usd(discount), Bright);
        } else {
            self.total("ABOVE SETTLEMENT", usd(Money::ZERO - discount), Bright);
        }
        self.space();
        if desk == Desk::Storm {
            self.amount(
                format!("Put strike value   {} × ${}", loan.tokens, loan.strike),
                usd(strike),
            );
            self.amount("− Amount borrowed", usd(loan.principal));
            self.total("CUSHION ABOVE LOAN", usd(cushion), Win);
            self.space();
            self.separator();
            if rec.principal_loss > Money::ZERO {
                self.total(
                    &format!("{} discount − {} cushion", usd(discount), usd(cushion)),
                    usd(rec.principal_loss),
                    Alert,
                );
                self.space();
                self.space();
                self.para(
                    Win,
                    "The put covered the fall to settlement. Selling below that price \
                     used up the cushion.",
                );
            } else {
                self.total("OWED", dollars(loan.due()), Heading);
                self.space();
                self.para(
                    Win,
                    "The sale and put returned everything you lent. Only a loan loss counts toward this goal.",
                );
            }
        } else {
            self.amount("Sale + paid put", usd(c.sale.price + market.put));
            self.amount("Owed", dollars(loan.due()));
            self.amount("− Paid", dollars(rec.vault));
            self.separator();
            self.total("STILL DUE", dollars(loan.due() - rec.vault), Bright);
            self.space();
            self.para(
                Net,
                "Repay the loan first, then interest. The borrower receives any surplus.",
            );
        }
    }

    fn late_settlement(&mut self, c: Clearing, late_put: Money, late: Recovery) {
        let at_sale = c.market.resolve(c.sale);
        let loan = c.market.loan;
        let extra = late.vault - at_sale.vault;
        self.section("IF THE PUT PAYS LATER", "AT +36h");
        self.space();
        self.amount("Loan loss at sale", usd(at_sale.principal_loss));
        self.amount(
            "− Late put toward loan",
            usd(at_sale.principal_loss - late.principal_loss),
        );
        self.separator();
        self.total(
            "LOAN LOSS LEFT",
            usd(late.principal_loss),
            if late.principal_loss > Money::ZERO {
                Alert
            } else {
                Win
            },
        );
        self.space();
        let at = share(
            self.width,
            loan.principal - at_sale.principal_loss,
            loan.principal,
        );
        let after = share(
            self.width,
            loan.principal - late.principal_loss,
            loan.principal,
        );
        self.rows.push(vec![
            (Up, "█".repeat(at)),
            (Net, "▒".repeat(after - at)),
            (Line, "░".repeat(self.width - after)),
        ]);
        self.section("Sale cash       Late put", "Still owed");
        self.space();
        self.amount("Unpaid interest", usd(late.missed_interest));
        self.total(
            "Total amount still missing",
            dollars(loan.due() - late.vault),
            Bright,
        );
        self.separator();
        self.amount(
            format!("From {} put to lending vault", usd(late_put)),
            usd(extra),
        );
        self.amount("Extra to borrower", usd(late.surplus - at_sale.surplus));
        self.space();
        self.line(Win, "Late cash cannot change the amount at sale.");
    }

    fn pending(&mut self, market: Auction) {
        self.section("MARKET HOLDS", "AWAITING SALE");
        self.space();
        self.amount("Tokens", format!("{} tokens", market.loan.tokens));
        self.total("Settled put", usd(market.put), Bright);
        self.space();
        self.separator();
        self.space();
        self.amount("Paid to the lending vault", "$0");
        self.amount("Loan outstanding", usd(market.loan.principal));
        self.space();
        self.total("REALIZED LOSS", "None booked", Win);
        self.space();
        self.separator();
        self.space();
        self.para(
            Body,
            "The lot stays listed at the minimum ask. The put cash cannot move \
             to the lending vault before a sale.",
        );
    }

    fn repayment_cash(&mut self, loan: Loan, put: Money) {
        self.section("BORROWER CASH FLOW", "NO AUCTION");
        self.space();
        self.amount("Amount borrowed", dollars(loan.principal));
        self.amount("+ Interest", dollars(loan.interest(DAYS)));
        self.separator();
        self.total("CASH NEEDED UP FRONT", dollars(loan.due()), Bright);
        self.space();
        self.amount("− Put proceeds", dollars(put));
        self.space();
        self.total("YOU SPEND IN TOTAL", dollars(loan.due() - put), Bright);
        self.amount("Budget", "$5,000.00");
        self.separator();
        self.total(
            "OVER BUDGET",
            dollars(loan.due() - put - Money::dollars(5000)),
            Alert,
        );
        self.space();
        self.space();
        self.para(
            Net,
            "If you default instead, a dealer may take the whole lot.",
        );
    }

    fn rebuy_cash(&mut self, c: Clearing, purchase: Option<Money>) {
        let repay = c.market.loan.due() - c.market.put;
        self.section("BORROWER CASH FLOW", "AFTER DEFAULT");
        self.space();
        self.amount("Repay in grace, net of put", dollars(repay));
        self.space();
        self.separator();
        self.space();
        if let Some(outlay) = purchase {
            self.amount("Your winning bid", dollars(c.sale.price));
            self.amount(
                "− Borrower surplus",
                dollars(c.market.resolve(c.sale).surplus),
            );
            self.total("YOU SPEND IN TOTAL", dollars(outlay), Bright);
            self.space();
            self.amount("Saved against repayment", dollars(repay - outlay));
            self.amount("Budget", "$5,000.00");
            self.space();
            self.total("TOKENS BOUGHT BACK", "100 / 100", Win);
        } else {
            self.amount("Rival paid", dollars(c.sale.price));
            self.total("TOKENS KEPT", "0 / 100", Alert);
            self.space();
            self.para(
                Body,
                "Walking away gives up the tokens. A bid only gets them back if \
                 you win the entire lot.",
            );
        }
    }

    fn loan_cost(&mut self, loan: Loan, finish: i32) {
        self.section("AT EXPIRY", format!("TOKEN PRICE   ${finish}"));
        self.space();
        self.amount("Amount borrowed", dollars(loan.principal));
        self.amount("+ Interest", dollars(loan.interest(DAYS)));
        self.space();
        self.total("REPAYMENT DUE", dollars(loan.due()), Bright);
        self.space();
        self.separator();
        self.space();
        self.amount("Interest", dollars(loan.interest(DAYS)));
        self.amount("+ Put cost", dollars(loan.premium));
        self.amount("− Put payout", dollars(loan.payout(finish)));
        self.space();
        self.separator();
        self.space();
        self.total(
            "LOAN COST",
            format!(
                "You {}",
                crate::view::strikes::outcome(loan.financing_cost(finish))
            ),
            Bright,
        );
    }
}

//! Settlement receipts show the auction cash and the borrower's or vault's
//! economic result separately. Use the submitted outcome, never the first
//! quote, a newly selected bid or a rounded number parsed from a caption.
use super::*;
use floor_engine::{
    Clearing, DeskOutcome, Report,
    auction::{Auction, Recovery},
};

impl Sheet {
    pub(super) fn desk_receipt(&mut self, app: &App, desk: Desk, report: &Report, bill: bool) {
        use DeskOutcome::*;
        let (stage, reason) = match report.outcome {
            Listed { .. } => (
                "DUTCH AUCTION   /   STILL LISTED",
                "Both buyers bid below the minimum ask. No sale took place.".into(),
            ),
            Sold(c) if desk == Desk::Storm => {
                let loss = c.market.resolve(c.sale).principal_loss;
                (
                    "DUTCH AUCTION   /   SIMULATED USDC",
                    format!(
                        "The vault lost {} of principal. The target was $700.",
                        usd(loss)
                    ),
                )
            }
            Sold(_) => (
                "DUTCH AUCTION   /   SIMULATED USDC",
                report.miss.clone().unwrap_or_default(),
            ),
            Rebuy { purchase, .. } => (
                "AFTER DEFAULT",
                match purchase {
                    Some(outlay) => format!(
                        "You kept the tokens and exceeded the budget by {}.",
                        dollars(outlay - Money::dollars(5000))
                    ),
                    None => "Your rival bought the entire lot. You have no tokens.".into(),
                },
            ),
            Repaid { loan, put } => (
                "REPAID IN GRACE",
                format!(
                    "You kept the tokens and exceeded the budget by {}.",
                    dollars(loan.due() - put - Money::dollars(5000))
                ),
            ),
            Unfunded { loan, available } => (
                "FUNDING CHECK",
                format!(
                    "Only {available} of the {} required puts were available.",
                    loan.tokens
                ),
            ),
            Funded { .. } => (
                "LATE PUT   /   SIMULATED USDC",
                "The vault was short at sale. The put had not paid yet.".into(),
            ),
            Borrowed { loan, target, .. } => (
                "AFTER EXPIRY",
                format!(
                    "Cash today missed the {} target by {}.",
                    usd(target),
                    dollars(target - loan.cash())
                ),
            ),
        };
        self.caption(
            if bill { "LOAN DESK" } else { "RESULT" },
            board_name(app),
            stage,
        );
        let lead = if bill {
            let loan = report.loan();
            let label = if matches!(report.outcome, Unfunded { .. }) {
                "REQUESTED"
            } else {
                "AT FUNDING"
            };
            let terms = format!(
                "Principal {}    Premium {}    Cash today {}    Strike ${}    7 days at 10% APR",
                usd(loan.principal),
                usd(loan.premium),
                usd(loan.cash()),
                loan.strike
            );
            badge(label, terms, Heading)
        } else {
            self.grade(app, reason)
        };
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
                    format!("{} per token", market.unit_ask(market.curve.seconds())),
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
                    ("EXPIRY", "The loan is due", "Principal plus interest."),
                    (
                        "IN GRACE",
                        "You repay the entire bill",
                        "Your collateral is released.",
                    ),
                    (
                        "AFTERWARD",
                        "Claim the paid put",
                        "The payout reduces your net outlay.",
                    ),
                ]);
                l.pad_to(14);
                l.separator();
                l.space();
                l.total("TOKENS KEPT", "100 / 100", Win);
                r.repayment_cash(loan, put);
            }
            Unfunded { loan, available } => {
                l.section(
                    "INCOMPLETE COVER",
                    format!("{} PRINCIPAL", usd(loan.principal)),
                );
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
                r.section("BEFORE FUNDING", format!("${} STRIKE", loan.strike));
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
                r.total("PRINCIPAL ADVANCED", "$0", Bright);
            }
            Borrowed {
                loan,
                finish,
                target,
            } => {
                l.section(
                    "AT FUNDING",
                    format!("{} TOKENS   /   ${} STRIKE", loan.tokens, loan.strike),
                );
                l.space();
                l.cap(loan);
                l.space();
                l.amount("Borrowed principal", dollars(loan.principal));
                l.amount("− Full premium", dollars(loan.premium));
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
        if bill {
            let note = match report.outcome {
                Unfunded { .. } => "These terms were quoted. No money changed hands.",
                Borrowed { .. } => "Financing cost = interest + premium − put payout.",
                Repaid { .. } => "Repayment returns the collateral. Claim the paid put afterward.",
                Sold(_) | Rebuy { .. } | Funded { .. } | Listed { .. } => {
                    "Principal loss excludes unpaid interest."
                }
            };
            self.split((Net, note.into()), (Net, FLOOR.into()));
            self.controls = "[ENTER] return    [?] field guide".into();
            return;
        }
        if app.round.score().is_some() {
            self.line(
                Heading,
                if report.efficient {
                    app.round.board.lesson
                } else {
                    "Cash target met. A cheaper loan was available."
                },
            );
        } else if let Some(c) = report.clearing()
            && desk == Desk::Storm
        {
            let rec = c.market.resolve(c.sale);
            self.end_note(
                format!(
                    "Total shortfall   {}   =   {} principal  +  {} interest",
                    dollars(rec.principal_loss + rec.missed_interest),
                    usd(rec.principal_loss),
                    dollars(rec.missed_interest)
                ),
                "ONLY PRINCIPAL COUNTS",
            );
        } else {
            self.line(Heading, app.round.board.objective);
        }
        self.result_keys(
            app,
            if matches!(desk, Desk::Headroom | Desk::Credit) {
                "[1–3] choose"
            } else {
                "[1–5] choose"
            },
        );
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
            format!("{} tokens × {}", loan.tokens, c.unit_price()),
            usd(c.sale.price),
        );
        self.amount("+ Put available at sale", usd(market.put));
        if rec.surplus > Money::ZERO {
            self.amount("− Borrower surplus", usd(rec.surplus));
        }
        self.separator();
        self.total("CASH TO VAULT", usd(rec.vault), Bright);
        self.space();
        let recovered = loan.principal - rec.principal_loss;
        self.meter(share(self.width, recovered, loan.principal), Up, Line);
        self.split(
            (Net, "Repaid principal".into()),
            (Net, "Missing principal".into()),
        );
        self.space();
        self.amount("Original principal", usd(loan.principal));
        self.amount("− Principal repaid", usd(recovered));
        self.total(
            "PRINCIPAL LOST",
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
                format!("Strike value   {} × ${}", loan.tokens, loan.strike),
                usd(strike),
            );
            self.amount("− Principal", usd(loan.principal));
            self.total("CUSHION ABOVE PRINCIPAL", usd(cushion), Win);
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
                self.total("VAULT DUE", dollars(loan.due()), Heading);
                self.space();
                self.para(
                    Win,
                    "The proceeds covered the entire principal. Only unpaid principal \
                     counts toward this goal.",
                );
            }
        } else {
            self.amount("Sale + paid put", usd(c.sale.price + market.put));
            self.amount("Vault due", dollars(loan.due()));
            self.amount("− Vault paid", dollars(rec.vault));
            self.separator();
            self.total("STILL DUE", dollars(loan.due() - rec.vault), Bright);
            self.space();
            self.para(
                Net,
                "Repay principal first, then interest. The borrower receives any surplus.",
            );
        }
    }

    fn late_settlement(&mut self, c: Clearing, late_put: Money, late: Recovery) {
        let at_sale = c.market.resolve(c.sale);
        let loan = c.market.loan;
        let extra = late.vault - at_sale.vault;
        self.section("IF THE PUT PAYS LATER", "AT +36h");
        self.space();
        self.amount("Unpaid principal at sale", usd(at_sale.principal_loss));
        self.amount(
            "− Late put to principal",
            usd(at_sale.principal_loss - late.principal_loss),
        );
        self.separator();
        self.total(
            "PRINCIPAL STILL LOST",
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
        self.section("Sale cash       Late put", "Still short");
        self.space();
        self.amount("Unpaid interest", usd(late.missed_interest));
        self.total(
            "Total amount still missing",
            dollars(loan.due() - late.vault),
            Bright,
        );
        self.separator();
        self.amount(format!("{} put to vault", usd(late_put)), usd(extra));
        self.amount("Extra to borrower", usd(late.surplus - at_sale.surplus));
        self.space();
        self.line(Win, "Late cash cannot change the amount at sale.");
    }

    fn pending(&mut self, market: Auction) {
        self.section("MARKET HOLDS", "AWAITING BUYER");
        self.space();
        self.amount("Collateral", format!("{} tokens", market.loan.tokens));
        self.total("Settled put", usd(market.put), Bright);
        self.space();
        self.separator();
        self.space();
        self.amount("Vault receipts", "$0");
        self.amount("Principal outstanding", usd(market.loan.principal));
        self.space();
        self.total("REALIZED LOSS", "None booked", Win);
        self.space();
        self.separator();
        self.space();
        self.para(
            Body,
            "The lot stays listed at the minimum ask. The put cash cannot move \
             to the vault before a sale.",
        );
    }

    fn repayment_cash(&mut self, loan: Loan, put: Money) {
        self.section("BORROWER CASH FLOW", "NO AUCTION");
        self.space();
        self.amount("Principal", dollars(loan.principal));
        self.amount("+ Interest", dollars(loan.interest(DAYS)));
        self.separator();
        self.total("CASH NEEDED UP FRONT", dollars(loan.due()), Bright);
        self.space();
        self.amount("− Put proceeds", dollars(put));
        self.space();
        self.total("NET OUTLAY", dollars(loan.due() - put), Bright);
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
            "If you default instead, another buyer may take the whole lot.",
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
            self.total("NET OUTLAY", dollars(outlay), Bright);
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
        self.amount("Principal", dollars(loan.principal));
        self.amount("+ Interest", dollars(loan.interest(DAYS)));
        self.space();
        self.total("REPAYMENT DUE", dollars(loan.due()), Bright);
        self.space();
        self.separator();
        self.space();
        self.amount("Interest", dollars(loan.interest(DAYS)));
        self.amount("+ Premium", dollars(loan.premium));
        self.amount("− Put payout", dollars(loan.payout(finish)));
        self.space();
        self.separator();
        self.space();
        self.total(
            "FINANCING COST",
            dollars(loan.financing_cost(finish)),
            Bright,
        );
    }
}

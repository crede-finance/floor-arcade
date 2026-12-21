use super::*;
use floor_engine::{auction::Auction, *};
pub(super) fn below_minimum(market: Auction) -> String {
    format!(
        "Below minimum of {}",
        usd(market.unit_ask(market.curve.seconds()))
    )
}

pub(super) fn choice_keys(enabled: &[usize]) -> String {
    match enabled {
        [first, .., last] if last - first + 1 == enabled.len() => {
            format!("{}–{}", first + 1, last + 1)
        }
        _ => enabled
            .iter()
            .map(|i| (i + 1).to_string())
            .collect::<Vec<_>>()
            .join(","),
    }
}

impl Sheet {
    pub(super) fn game(&mut self, a: &App) {
        let round = &a.round;
        let puzzle = &round.board.puzzle;
        match (&round.phase, puzzle) {
            (Phase::Choose(i), _) => {
                let enabled = puzzle.available_choices();
                self.controls = if enabled.len() == 1 {
                    "Enter confirm".into()
                } else {
                    format!("↑↓ or {} choose   Enter confirm", choice_keys(&enabled))
                };
                match puzzle {
                    Puzzle::Path(t) => self.offers(t, *i),
                    Puzzle::Decision(d) => self.decisions(round.board.objective, *d, *i),
                }
            }
            (Phase::Arrange(p), Puzzle::Path(t)) => self.plan(a, t, p),
            (Phase::Result(Receipt::Path { replay, .. }), Puzzle::Path(t)) => {
                self.comparison(a, t, replay)
            }
            (Phase::Result(Receipt::Decision(report)), Puzzle::Decision(d)) => {
                self.receipt(a, *d, report)
            }
            _ => unreachable!(),
        }
        if round.step_hint > 0 && !matches!(round.phase, Phase::Result(_)) {
            self.para(
                Heading,
                &format!("HINT {}   {}", round.step_hint, round.hint()),
            );
        }
    }
    fn decisions(&mut self, goal: &str, d: Desk, index: usize) {
        self.goal(goal);
        let choices = d.choices();
        let enabled = d.available_choices();
        let lender = matches!(d, Desk::Storm | Desk::Surplus);
        if lender {
            let m = d.bid_market().unwrap();
            let owed = if d == Desk::Storm {
                m.loan.principal
            } else {
                m.loan.due()
            };
            self.para(
                Body,
                &format!(
                    "{} {} - {} put paid = {} left.",
                    if d == Desk::Storm {
                        "You lent"
                    } else {
                        "You are owed"
                    },
                    usd(owed),
                    usd(m.put),
                    usd(d.outstanding())
                ),
            );
            self.rule("PICK A SALE PRICE PER TOKEN");
        } else if d == Desk::Credit {
            let c = d.credit_sale();
            self.para(Body,&format!("The put is late. The sale brings {} x {} = {}. You need one put per token to lend.",c.market.loan.tokens,usd(c.unit_price()),usd(c.sale.price)));
            self.rule("PICK A LOAN      DUE AT SALE       PUTS AVAILABLE");
        } else if d == Desk::BuyBack {
            self.para(Body,&format!("Repay or try to buy back the lot after default. Your rival bids ${} and wins ties.",d.rival_limit().unwrap()));
            self.rule("CHOOSE HOW TO KEEP THE TOKENS");
        } else {
            self.para(Body,"A put pays for each dollar below the put strike. The last two columns show what the put pays.");
            let (low, high) = Desk::HEADROOM_FORECAST;
            self.rule(&format!(
                "PUT STRIKE    PUT COST    CASH TODAY    AT ${low}   AT ${high}"
            ));
        }
        for (i, c) in choices.iter().enumerate() {
            let blocked = !enabled.contains(&i);
            let line = match *c {
                Choice::Limit(limit) if blocked => {
                    format!("${limit}   {}", below_minimum(d.bid_market().unwrap()))
                }
                Choice::Limit(limit) if lender => format!("${limit}"),
                Choice::Limit(limit) => format!(
                    "Bid ${limit} each. Spend {} if you win.",
                    usd(d.bid_market().unwrap().preview_bid(limit).unwrap().price)
                ),
                Choice::Repay => format!(
                    "Repay. You spend {} and keep the tokens.",
                    usd(d.repay_cost())
                ),
                Choice::Walk => "Walk away. Spend $0 and give up the tokens.".into(),
                Choice::Fund { loan, available } => format!(
                    "Loan {}       {:>10}          {available}/{}  {}",
                    i + 1,
                    usd(loan.due()),
                    loan.tokens,
                    if blocked { "Missing puts" } else { "" }
                ),
                Choice::Borrow { loan, .. } => format!(
                    "${:<8}{:>10}{:>14}{:>11}{:>9}",
                    loan.strike,
                    usd(loan.premium),
                    usd(loan.cash()),
                    strikes::payout(loan, Desk::HEADROOM_FORECAST.0),
                    strikes::payout(loan, Desk::HEADROOM_FORECAST.1)
                ),
            };
            self.ink_choice(
                if i == index {
                    Selected
                } else if blocked {
                    Dim
                } else {
                    Body
                },
                format!(
                    "{}{}  {line}",
                    if blocked {
                        "×"
                    } else if i == index {
                        "▸"
                    } else {
                        " "
                    },
                    i + 1
                ),
            );
        }
        if lender && let Choice::Limit(limit) = choices[index] {
            let m = d.bid_market().unwrap();
            let sale = m.preview_bid(limit).unwrap();
            self.line(
                Bright,
                format!(
                    "${limit} x {} tokens = {}   ◆ selected sale",
                    m.loan.tokens,
                    usd(sale.price)
                ),
            );
            self.rows.extend(
                bidding::ask_curve(
                    self.width,
                    self.remaining().saturating_sub(2).clamp(5, 12),
                    m,
                    Some(sale),
                )
                .rows(),
            );
        }
    }
    fn receipt(&mut self, a: &App, d: Desk, r: &Report) {
        self.verdict(a, r.miss.as_deref(), "WHAT HAPPENED");
        self.gap();
        match r.outcome {
            DeskOutcome::Sold(c) | DeskOutcome::Funded { clearing: c, .. } => {
                let m = c.market;
                let paid = m.resolve(c.sale);
                self.para(
                    Heading,
                    &format!(
                        "Sale {} x {} tokens = {}.",
                        usd(c.unit_price()),
                        m.loan.tokens,
                        usd(c.sale.price)
                    ),
                );
                self.para(
                    Body,
                    &format!(
                        "{} sale + {} put. You received {}.",
                        usd(c.sale.price),
                        usd(m.put),
                        usd(paid.vault)
                    ),
                );
                if d == Desk::Storm {
                    if r.miss.is_none() {
                        self.line(
                            Bright,
                            format!(
                                "You lost {} of the {} you lent.",
                                usd(paid.principal_loss),
                                usd(m.loan.principal)
                            ),
                        )
                    }
                } else {
                    self.line(
                        Bright,
                        format!(
                            "Owed {}. The borrower gets {}.",
                            usd(m.loan.due()),
                            usd(paid.surplus)
                        ),
                    )
                }
            }
            DeskOutcome::Borrowed { loan, finish, .. } => {
                self.line(
                    Body,
                    format!("Cash today {}. Final price ${finish}.", usd(loan.cash())),
                );
                self.para(
                    Heading,
                    &format!(
                        "{} interest + {} put cost - {} paid. You {}.",
                        usd(loan.interest(DAYS)),
                        usd(loan.premium),
                        usd(loan.payout(finish)),
                        strikes::outcome(loan.financing_cost(finish))
                    ),
                );
            }
            DeskOutcome::Repaid { loan, put } => self.para(
                Heading,
                &format!(
                    "{} due - {} put = {} spent.",
                    usd(loan.due()),
                    usd(put),
                    usd(d.repay_cost())
                ),
            ),
            DeskOutcome::Rebuy {
                purchase: Some(p), ..
            } => self.line(
                Heading,
                format!("You spent {} and kept your tokens.", usd(p)),
            ),
            _ => {}
        }
        if r.miss.is_none() && d != Desk::Storm {
            self.gap();
            self.para(Net, a.round.board.lesson)
        }
    }
}

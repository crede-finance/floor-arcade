use super::{App, Ink::*, Sheet, WIDE, charts::View};
use floor_engine::{Choice, Desk, Finish, Level, Phase, Plan, Puzzle, Receipt, Replay, Tape};

impl Sheet {
    pub(super) fn game(&mut self, app: &App) {
        let round = &app.round;
        let board = &round.board;
        let level = board.level;
        if self.width >= WIDE && matches!(round.phase, Phase::Result(_)) && self.wide_stage(app) {
            return;
        }
        self.split(
            (Heading, super::board_name(app)),
            (Dim, level.role().name().into()),
        );
        self.gap();
        let wide = self.width >= WIDE;
        match (&board.puzzle, &round.phase) {
            (Puzzle::Path(tape), Phase::Choose(i)) => {
                self.offers(tape, *i);
            }
            (Puzzle::Decision(desk), Phase::Choose(i)) => {
                self.decisions(board.objective, *desk, *i)
            }
            (Puzzle::Path(tape), Phase::Arrange(plan)) => self.plan(app, tape, plan),
            (_, Phase::Result(receipt)) => self.result(app, receipt),
            (Puzzle::Decision(_), Phase::Arrange(_)) => {
                unreachable!("desk choices have no price path")
            }
        }
    }

    fn result(&mut self, app: &App, receipt: &Receipt) {
        let board = &app.round.board;
        if let Some(count) = app.reveal
            && let Receipt::Path { replay, .. } = receipt
        {
            self.replaying(app, replay, count);
            return;
        }
        let won = app.round.score();
        if let Some(stars) = won {
            let (title, score) = if stars == 0 {
                (" PRACTICE SOLVED! ", "Ready for board 1".into())
            } else {
                (
                    " PUZZLE SOLVED! ",
                    format!(
                        "{}{}   {stars} / 3 stars",
                        "*".repeat(stars as usize),
                        "·".repeat(3 - stars as usize)
                    ),
                )
            };
            self.split((Selected, title.into()), (Win, score));
        } else {
            let reason = receipt.miss().unwrap_or_default();
            if reason.chars().count() + 7 <= self.width {
                self.rows.push(vec![
                    (Selected, " MISS ".into()),
                    (Alert, format!(" {reason}")),
                ]);
            } else {
                self.para(Alert, &format!("MISS   {reason}"));
            }
        }
        let chart_at = self.rows.len();
        match receipt {
            Receipt::Path {
                replay: r,
                swaps,
                best,
            } => {
                if board.level == Level::Practice {
                    self.inspect(r, r.critical_day(), false);
                } else {
                    if let Puzzle::Path(t) = &board.puzzle
                        && let Finish::Bell { low, high, .. } = t.finish
                    {
                        self.line(
                            Heading,
                            format!(
                                "BELL ${}   Financing cost   ${low} {} / ${high} {}",
                                r.price,
                                r.loan.financing_cost(low),
                                r.loan.financing_cost(high)
                            ),
                        );
                    }
                    if won.is_some() {
                        self.line(
                            Dim,
                            format!(
                                "Swaps {swaps}   Best financing cost {} in {} swap{}",
                                best.cost,
                                best.swaps,
                                if best.swaps == 1 { "" } else { "s" }
                            ),
                        );
                    }
                }
            }
            Receipt::Decision(report) => {
                self.gap();
                if !report.notes.is_empty() {
                    let label = match board.level {
                        Level::Headroom => "BORROWER   /   AT EXPIRY",
                        Level::Credit if report.clearing().is_some() => {
                            "AFTER THE SALE   /   LATE PUT"
                        }
                        Level::Credit => "FUNDING CHECK",
                        Level::BuyBack => "BORROWER   /   TOKENS AND CASH",
                        _ => "AUCTION   /   STILL LISTED",
                    };
                    if report.clearing().is_none() {
                        self.panel(
                            label,
                            report
                                .notes
                                .iter()
                                .map(|line| vec![(Body, line.clone())])
                                .collect(),
                        );
                    } else {
                        self.rule(label);
                        for note in &report.notes {
                            self.para(Body, note);
                        }
                    }
                }
                if won.is_some() && !report.efficient {
                    self.line(Heading, "Cash target met. A cheaper loan was available.");
                }
            }
        }
        self.gap();
        if matches!(receipt, Receipt::Path { .. }) {
            self.line(Heading, "Floor keeps the same bill in any order.");
        }
        if won.is_some() {
            self.para(Body, board.lesson);
            if self.height >= 30 {
                self.line(
                    Dim,
                    format!(
                        "Attempts {}   Hints {}   ? scoring   V details",
                        app.round.attempts, app.round.hints
                    ),
                );
            }
            self.controls = if app.progress.complete() && !app.daily {
                "Enter finish campaign   R replay   C print   V bill"
            } else {
                "Enter continue   R replay   C print   V bill"
            }
            .into();
        } else {
            self.goal(board.objective);
            let picks = match &board.puzzle {
                Puzzle::Path(tape) if tape.loans.len() > 1 => "pick strike",
                Puzzle::Path(_) => "pick day",
                Puzzle::Decision(_) => "choose",
            };
            self.controls = format!("Number keys {picks}   Enter retry   H hint   V bill");
        }
        if let Receipt::Decision(report) = receipt
            && let Some(sale) = report.clearing()
        {
            let room = self.remaining();
            let text = self.rows.split_off(chart_at);
            self.recovery_panel(sale, room);
            self.rows.extend(text);
        }
        if let Receipt::Path { replay, .. } = receipt
            && let Puzzle::Path(tape) = &board.puzzle
        {
            let room = self.remaining();
            let receipt = self.rows.split_off(chart_at);
            if board.level == Level::Practice {
                self.path(replay, View::Review, tape.finish, room);
            } else {
                self.comparison(replay, tape.finish, room);
            }
            self.rows.extend(receipt);
        }
    }

    fn replaying(&mut self, app: &App, r: &Replay, count: usize) {
        let Puzzle::Path(tape) = &app.round.board.puzzle else {
            unreachable!()
        };
        let n = r.candles.len();
        let title = match tape.finish {
            Finish::Bell { .. } if count == n => {
                "CLOSING BELL   /   Awaiting the last print ...".to_owned()
            }
            Finish::Bell { .. } if count > n => format!(
                "CLOSING BELL   /   ${}    Put {}",
                r.price,
                r.loan.payout(r.price)
            ),
            _ => format!("REPLAY   /   DAY {count} OF {n}"),
        };
        self.split((Heading, title), (Dim, "Follow the lows".into()));
        self.gap();
        self.path(
            r,
            View::Replay(count),
            tape.finish,
            self.remaining().saturating_sub(2),
        );
        let status = r.sale.filter(|&day| count > day).map_or_else(
            || "MARGIN   Holding all 50 tokens".to_owned(),
            |day| {
                format!(
                    "MARGIN   X  Sold D{} at {} on a ${} low",
                    day + 1,
                    r.candles[day].line,
                    r.candles[day].low
                )
            },
        );
        self.line(Heading, status);
        self.line(Net, "FLOOR    Same bill in any order.");
        self.controls = "Enter skip replay".into();
    }
}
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
}
use super::usd;
use super::{bidding, strikes};
use floor_engine::auction::Auction;

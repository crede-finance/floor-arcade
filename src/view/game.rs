use super::{App, Ink::*, Sheet, WIDE, charts::View};
use floor_engine::{Choice, Desk, Finish, Level, Phase, Plan, Puzzle, Receipt, Replay, Tape};

impl Sheet {
    pub(super) fn game(&mut self, app: &App) {
        let round = &app.round;
        let board = &round.board;
        let level = board.level;
        if self.width >= WIDE && self.wide_stage(app) {
            return;
        }
        self.split(
            (Heading, super::board_name(app)),
            (Dim, level.role().label().into()),
        );
        self.gap();
        let wide = self.width >= WIDE;
        match (&board.puzzle, &round.phase) {
            (Puzzle::Path(tape), Phase::Choose(i))
                if wide && let Some(outlook) = tape.outlook() =>
            {
                self.wide_offers(&tape.loans, tape.goal, outlook, *i, board.objective);
            }
            (Puzzle::Path(tape), Phase::Choose(i)) => {
                self.goal(board.objective);
                self.para(Body, board.brief);
                self.offers(tape, *i);
            }
            (Puzzle::Decision(desk), Phase::Choose(i)) => {
                self.goal(board.objective);
                if wide && let Some(market) = desk.bid_market() {
                    self.wide_bids(*desk, market, *i);
                } else {
                    self.para(Body, board.brief);
                    self.decisions(*desk, *i);
                }
            }
            (Puzzle::Path(tape), Phase::Arrange(plan)) if wide => {
                self.wide_plan(app, tape, plan);
            }
            (Puzzle::Path(tape), Phase::Arrange(plan)) => {
                self.goal(board.objective);
                self.arrange(app, tape, level, plan);
            }
            (_, Phase::Result(receipt)) => self.result(app, receipt),
            (Puzzle::Decision(_), Phase::Arrange(_)) => {
                unreachable!("desk choices have no price path")
            }
        }
    }

    fn offers(&mut self, tape: &Tape, choice: usize) {
        self.gap();
        self.rule("1 / 2   PICK A STRIKE   /   50 TOKENS AT $180");
        self.line(
            Dim,
            "     STRIKE    PREMIUM    PRINCIPAL    CASH NOW    D1 LINE",
        );
        for (i, q) in tape.loans.iter().enumerate() {
            let mark = if choice == i { ">" } else { " " };
            self.choice(
                i == choice,
                format!(
                    "{mark} {}  {:<10}{:<11}{:<13}{:<12}{}",
                    i + 1,
                    format!("${}", q.strike),
                    q.premium.to_string(),
                    q.principal.to_string(),
                    q.cash().to_string(),
                    q.sale_line(1)
                ),
            );
        }
        self.gap();
        let loan = tape.loans[choice];
        if let Finish::Bell { low, high, .. } = tape.finish {
            self.line(Heading, "POSSIBLE BELL      PUT PAYOUT      FINANCING COST");
            for price in [low, high] {
                self.line(
                    Body,
                    format!(
                        "   ${price:<15}{:<16}{}",
                        loan.payout(price).to_string(),
                        loan.financing_cost(price)
                    ),
                );
            }
        }
        self.quote_panel(loan, self.remaining().saturating_sub(3));
        self.line(
            Net,
            "Put payout = $50 per dollar below the strike at expiry.",
        );
        self.line(Net, "Financing cost = interest + premium - put payout.");
        self.line(
            Heading,
            "Lock to see the week. R reopens offers as a retry.",
        );
        self.controls = "1-3 or ↑↓ select   [ENTER] lock strike   [H] hint   [V] bill".into();
    }

    fn decisions(&mut self, desk: Desk, choice: usize) {
        self.gap();
        match desk {
            Desk::Storm | Desk::Surplus | Desk::BuyBack => {
                let market = desk.bid_market().expect("a bidding desk has a market");
                let loan = market.loan;
                self.line(
                    Heading,
                    format!(
                        "Principal {}    Due {}    Paid put {}",
                        loan.principal,
                        loan.due(),
                        market.put
                    ),
                );
                if self.height >= 28 {
                    self.line(
                        Net,
                        format!(
                            "{} tokens    ${} strike    ${} settlement    {} premium",
                            loan.tokens, loan.strike, market.reference, loan.premium
                        ),
                    );
                }
                self.line(
                    Body,
                    if desk == Desk::BuyBack {
                        "Only the winning bidder gets the tokens after default."
                    } else {
                        "Rival limit $29. The paid put stays locked until a sale."
                    },
                );
            }
            Desk::Credit => {
                self.rule("LENDER   /   100 TOKENS   /   100 PUTS REQUIRED");
                self.line(Net, "$90 strike    $125 premium    10% APR for 7 days");
                self.line(
                    Heading,
                    "    PRINCIPAL      INTEREST      DUE AT SALE     PUTS",
                );
            }
            Desk::Headroom => {
                self.rule("BORROW THE MAXIMUM   /   7 DAYS AT 10% APR");
                self.line(
                    Net,
                    "Screen prices a small trade. Full covers all 100 puts.",
                );
                self.line(
                    Heading,
                    "    STRIKE    SCREEN    FULL     PRINCIPAL     CASH TODAY",
                );
            }
        }
        let choices = desk.choices();
        let room = self.remaining().saturating_sub(choices.len());
        let action = match desk {
            Desk::Storm | Desk::Surplus => "bid",
            Desk::BuyBack => "commit",
            Desk::Credit => "fund",
            Desk::Headroom => "borrow",
        };
        self.controls = format!(
            "1-{} or ↑↓ select   [ENTER] {action}   [H] hint   [V] bill",
            choices.len()
        );
        let selected = choices[choice];
        if let Some(market) = desk.bid_market() {
            if let Choice::Limit(limit) = selected
                && matches!(desk, Desk::Storm | Desk::Surplus)
            {
                self.auction_chart(market, selected, room.saturating_sub(1));
                self.lot_limits(&choices, choice, market.loan.tokens, limit);
                return;
            }
            self.auction_chart(market, selected, room);
        }
        for (i, option) in choices.iter().copied().enumerate() {
            let name = match option {
                Choice::Limit(limit) => format!(
                    "Default and bid   ${limit}/token   ${} lot limit",
                    limit * desk.loan().tokens
                ),
                Choice::Repay => "Repay in grace and claim the put".into(),
                Choice::Walk => "Default and walk away".into(),
                Choice::Fund { loan, available } => format!(
                    "{:<15}{:<14}{:<16}{available}/{}",
                    loan.principal.to_string(),
                    loan.interest(7).to_string(),
                    loan.due().to_string(),
                    loan.tokens
                ),
                Choice::Borrow { loan, screen } => format!(
                    "{:<10}{:<10}{:<9}{:<14}{}",
                    format!("${}", loan.strike),
                    screen.to_string(),
                    loan.premium.to_string(),
                    loan.principal.to_string(),
                    loan.cash()
                ),
            };
            let mark = if choice == i { ">" } else { " " };
            self.choice(choice == i, format!("{mark} {} {name}", i + 1));
        }
        match selected {
            Choice::Borrow { loan, .. } => self.quote_panel(loan, room),
            Choice::Fund { loan, available } => self.credit_timeline(loan, available, room),
            Choice::Repay | Choice::Walk | Choice::Limit(_) => {}
        }
    }

    fn arrange(&mut self, app: &App, tape: &Tape, level: Level, plan: &Plan) {
        let r = tape
            .play(plan.offer, &plan.swaps)
            .expect("plan has valid days");
        let n = tape.cards.len();
        match level {
            Level::Practice => {
                self.para(
                    Body,
                    "Each move changes the close. A wick dips lower first.",
                );
                self.para(
                    Net,
                    "Margin sells at 80% loan-to-value. Floor rides out the dip.",
                );
            }
            Level::Bounce => self.para(
                Body,
                "The first low on or below the line sells all 50 tokens.",
            ),
            _ => {
                let stage = if tape.loans.len() > 1 { "2/2   " } else { "" };
                self.line(
                    Net,
                    format!(
                        "{stage}Strike ${}   Premium {}   Cash today {}",
                        r.loan.strike,
                        r.loan.premium,
                        r.loan.cash()
                    ),
                );
                if let Finish::Bell { low, high, .. } = tape.finish {
                    self.line(
                        Body,
                        format!("After day 7   ${low} or ${high}   /   Both must stay safe."),
                    );
                } else if level == Level::Gap {
                    self.para(
                        Body,
                        "Keep every low above the line. The put pays $50 per $1 gap.",
                    );
                }
            }
        }
        let moves = plan.swaps.len();
        let prompt = if let Some(day) = plan.first {
            format!("Day {} picked. Pick another to swap.", day + 1)
        } else if moves == 0 {
            format!("Press two numbers (1-{n}) to swap day cards.")
        } else if moves < tape.max_swaps {
            "Enter to replay or swap another pair.".into()
        } else {
            "Plan ready. Enter to replay.".into()
        };
        let history = plan
            .swaps
            .iter()
            .map(|p| format!("{}-{}", p.a + 1, p.b + 1))
            .collect::<Vec<_>>()
            .join(" ");
        let count = format!("Swaps {moves}/{}", tape.max_swaps);
        let counter = if history.is_empty() {
            count
        } else {
            format!("{history}   {count}")
        };
        self.gap();
        let focus = app.focused_day(&r);
        let boxed = self.height >= 29;
        let space = usize::from(self.height >= 32);
        let room = self
            .remaining()
            .saturating_sub(if boxed { 5 } else { 3 } + space);
        self.path(
            &r,
            View::Plan {
                focus,
                picked: plan.first,
            },
            Finish::Close,
            room,
        );
        if space > 0 {
            self.space();
        }
        self.inspect(&r, focus, boxed);
        self.split((Win, prompt), (Heading, counter));
        self.controls = if moves == tape.max_swaps {
            "[ENTER] replay   [U] undo   [←→] inspect   H hint   V bill"
        } else {
            "[←→] inspect  [Space] pick  U undo  R reset  H hint  V bill"
        }
        .into();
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

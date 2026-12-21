//! A guide explains a mechanic without grading a draft. Only H spends a hint.
//! Loan details follow the highlighted quote until the player locks it.
use super::{App, FLOOR, Ink::*, Overlay, Page, Sheet, strikes::outcome, usd};
use floor_engine::{Choice, DAYS, Desk, Level, OPEN_PRICE, Phase, Puzzle, Receipt, Replay};

impl Sheet {
    pub(super) fn dialog(&mut self, app: &App, overlay: Overlay) {
        if overlay == Overlay::Bill
            && let (Puzzle::Path(t), Phase::Choose(i)) = (&app.round.board.puzzle, &app.round.phase)
            && let Some(floor_engine::Outlook::Bell { low, high }) = t.outlook()
        {
            self.ending_bill(t, *i, low, high);
            return;
        }
        if self.width >= super::WIDE && overlay == Overlay::Bill {
            self.loan_desk(app);
            return;
        }
        self.controls = "Enter return    Q quit".into();
        match overlay {
            Overlay::Quit => {
                self.center(Selected, "LEAVE THE ARCADE?");
                self.space();
                self.center(
                    Body,
                    if app.page == Page::Game && app.round.score().is_none() {
                        "Your unfinished round will be lost."
                    } else {
                        "End this session and return to the terminal?"
                    },
                );
                self.space();
                self.center(Heading, "[Y]  Quit         [N]  Stay");
                self.controls = "Y or Enter quit    N or Esc stay".into();
            }
            Overlay::Card => {
                let rows = app
                    .card()
                    .lines()
                    .map(|line| vec![(Win, line.to_owned())])
                    .collect();
                self.panel("PRINTED TO TERMINAL   /   GAME STILL RUNNING", rows);
                self.space();
                self.center(Body, "Select this text or use terminal scrollback.");
                self.controls = "Enter return    Q quit".into();
            }
            Overlay::Help => self.help(app),
            Overlay::Bill => self.bill(app),
        }
    }

    fn help(&mut self, app: &App) {
        let board = &app.round.board;
        self.rule("FIELD GUIDE   /   NO SOLUTIONS");
        if app.page == Page::Game {
            self.goal(board.objective);
            self.para(Body, board.brief);
            self.gap();
        }
        let desk = match (&board.puzzle, app.page) {
            (Puzzle::Decision(desk), Page::Game) => Some(desk),
            _ => None,
        };
        match desk {
            None => {
                let trader = board.level == Level::Bounce;
                self.para(Heading, if trader {
                    "The ordinary loan sells the borrower's tokens as soon as the price touches the sale line."
                } else {
                    "An ordinary loan can sell your stock early. Traders call it a margin loan. A Floor loan lets you wait until repayment."
                });
                self.panel(
                    "ONE DAY   /   MOVE +5   /   WICK ↓25",
                    vec![
                        vec![(
                            Up,
                            "     $185                             ┌──◆ CLOSE".into(),
                        )],
                        vec![(Body, "     $180 OPEN ───┐                   │".into())],
                        vec![
                            (Line, "     $158 LINE ┄┄┄".into()),
                            (Selected, "X".into()),
                            (Line, "┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┼┄┄┄  SALE".into()),
                        ],
                        vec![(
                            Line,
                            "     $155         └─────────▼─────────┘   LOWEST".into(),
                        )],
                    ],
                );
                self.para(Body, "Add the move to the open for the close. Subtract the wick from the lower of those two prices for the low.");
                self.para(Heading,"This day closes up $5. The ordinary loan already sold at $158 on the way down.");
                self.gap();
                self.rule("SWAP WHOLE CARDS");
                self.para(Body,"Each close opens the next day. Pick two numbers to swap the moves and their wicks. The price path changes. The final sum stays the same.");
                self.para(Net,"← → inspect a day. Space picks it. U undoes. Enter runs the plan. V shows the exact sale line each day.");
            }
            Some(Desk::Storm | Desk::Surplus) => {
                self.para(Heading,"You lent the money. Pick the sale price that produces the requested repayment. The chart marks when the falling price reaches it.");
                self.waterfall();
            }
            Some(Desk::BuyBack) => {
                self.rule("DUTCH AUCTION   /   ONE LOT");
                self.para(Body,"The ask falls over time. Your limit is the most you will pay per token. Multiply by 100 for the whole lot.");
                self.para(Heading,"◆ marks when the ask reaches your limit. A rival can buy first and wins a tie. Below $30 your bid never fills.");
                self.gap();
                self.waterfall();
            }
            Some(Desk::Credit) => {
                self.rule("BEFORE YOU LEND");
                self.para(Body,"Check that you can buy a put for every token. Then compare what the lending vault is owed with the money on hand when the lot sells.");
                self.gap();
                self.waterfall();
            }
            Some(Desk::Headroom) => {
                self.rule("SIZE THE LOAN");
                self.para(Body,"A higher put strike supports more debt. The put cost comes out of the loan today. A small trade may cost less per token.");
                self.line(Heading, "Repayment cap = 95% x put strike x tokens");
                self.line(Heading, "Cash today = loan - put cost");
            }
        }
        self.gap();
        self.rule("SCORING");
        self.line(Body, "*     Solve the puzzle.");
        self.line(
            Body,
            if matches!(app.round.board.level, Level::Bell | Level::Futures) {
                "**    Lowest average cost over both bells, then fewest swaps."
            } else {
                "**    Lowest cost, then fewest swaps, or best decision."
            },
        );
        self.line(Body, "***   Do both on the first try. Hint 1 is free.");
        self.line(Net, "Hints 2 and 3 cap stars at 2. Practice is unscored.");
        if app.page == Page::Game {
            self.controls = "Enter return   V bill".into();
        }
    }

    fn waterfall(&mut self) {
        self.rule("WHO GETS PAID FIRST");
        self.para(Heading, "Lot sale + paid put → loan → interest → surplus");
        self.para(Body,"The lending vault gets the amount lent first, then interest. The borrower gets what is left. Put cash waits for a sale. A late put pays the lender first.");
    }

    fn bill(&mut self, app: &App) {
        let board = &app.round.board;
        if board.level == Level::Bounce {
            self.rule("ORDINARY LOAN   /   SIMULATED USDC");
            self.daily_prices(&app.bill_week().expect("trader week"));
            self.controls = "Enter return   ? rules".into();
            return;
        }
        self.rule("LOAN VIEW   /   SIMULATED USDC");
        match (&board.puzzle, &app.round.phase) {
            (Puzzle::Path(tape), phase) => {
                let week = app.bill_week();
                let loan = match phase {
                    Phase::Choose(i) => tape.loans[*i],
                    Phase::Arrange(_) | Phase::Result(_) => {
                        week.as_ref().expect("a price path").loan
                    }
                };
                if board.level == Level::Practice {
                    self.para(
                        Body,
                        "This three-day drill ends before repayment on day seven.",
                    );
                }
                if let Some(r) = week.as_deref() {
                    self.daily_prices(r);
                }
                self.gap();
                self.rule("FLOOR   /   7 DAYS AT 10% APR");
                self.line(
                    Heading,
                    format!(
                        "{} tokens at ${OPEN_PRICE}   Put strike ${}   Put cost {}",
                        loan.tokens,
                        loan.strike,
                        usd(loan.premium)
                    ),
                );
                self.line(
                    Body,
                    format!(
                        "Amount borrowed {}   Interest {}   Cash {}",
                        usd(loan.principal),
                        usd(loan.interest(DAYS)),
                        usd(loan.cash())
                    ),
                );
                self.line(
                    Body,
                    format!(
                        "Repay {}   95% repayment cap {}",
                        usd(loan.due()),
                        usd(loan.ceiling())
                    ),
                );
                self.gap();
                if let Phase::Result(Receipt::Path { replay, .. }) = phase
                    && board.level != Level::Practice
                {
                    self.para(
                        Body,
                        &format!(
                            "Floor cost = {} + {} put cost - {} payout = you {}.",
                            usd(loan.interest(DAYS)),
                            usd(loan.premium),
                            usd(loan.payout(replay.price)),
                            outcome(replay.cost())
                        ),
                    );
                    self.para(
                        Net,
                        "You repay with separate cash. The put pays in full if due.",
                    );
                } else {
                    self.para(
                        Net,
                        &format!(
                            "Put payout = {} x the gap below put strike at expiry.",
                            loan.tokens
                        ),
                    );
                    self.para(Net, "Loan cost = interest + put cost - put payout.");
                }
                self.para(
                    Body,
                    &format!("Sale line = debt to date / (80% x {} tokens).", loan.tokens),
                );
                self.para(Net, "Price moves exclude interest. No penalty or slippage.");
            }
            (Puzzle::Decision(desk), phase) => {
                self.goal(board.objective);
                self.para(Body, board.brief);
                self.gap();
                match phase {
                    Phase::Choose(i) => {
                        let choice = desk.choices()[*i];
                        let loan = match choice {
                            Choice::Borrow { loan, .. } | Choice::Fund { loan, .. } => loan,
                            Choice::Repay | Choice::Walk | Choice::Limit(_) => desk.loan(),
                        };
                        self.line(
                            Heading,
                            format!("Put cost {}   /   7 days at 10% APR", usd(loan.premium)),
                        );
                        self.quote_panel(loan, 8);
                        if let Some(market) = desk.bid_market() {
                            self.line(
                                Body,
                                format!(
                                    "Settled at ${}    Paid put {}",
                                    market.reference,
                                    usd(market.put)
                                ),
                            );
                        }
                    }
                    Phase::Result(Receipt::Decision(report)) => {
                        for line in report.lines() {
                            self.para(Net, &line);
                        }
                    }
                    _ => unreachable!("desks have no daily path"),
                }
                self.para(Body,"The 5% buffer applies to the amount borrowed plus interest. Interest rounds up once to a millionth of a dollar.");
                if *desk != Desk::Headroom {
                    self.waterfall();
                }
            }
        }
        self.gap();
        self.line(Win, FLOOR);
        self.controls = "Enter return   ? rules".into();
    }

    fn daily_prices(&mut self, r: &Replay) {
        self.line(
            Heading,
            "DAY     OPEN LOWEST     CLOSE   SALE LINE    ORDINARY",
        );
        for (i, c) in r.candles.iter().enumerate() {
            let (ink, state) = match r.sale {
                Some(day) if day == i => (Selected, "X SOLD"),
                Some(day) if day < i => (Dim, "Out"),
                _ => (Body, "Held"),
            };
            self.line(
                ink,
                format!(
                    " {:<7}${:<7}${:<7}${:<7}{:<13}{state}",
                    i + 1,
                    c.open,
                    c.low,
                    c.close,
                    usd(c.line)
                ),
            );
        }
    }
}

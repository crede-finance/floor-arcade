//! A guide explains a mechanic without grading a draft. Only H spends a hint.
//! Loan details follow the highlighted quote until the player locks it.
use super::{ARCADE, App, FLOOR, Ink::*, Overlay, Page, Sheet};
use floor_engine::{Choice, Desk, Level, Phase, Puzzle, Receipt, Replay};

impl Sheet {
    pub(super) fn complete(&mut self, app: &App) {
        self.center(Selected, "* * *   CAMPAIGN COMPLETE   * * *");
        self.gap();
        self.center(
            Win,
            &format!("All 12 solved    /    {} of 36 stars", app.progress.total()),
        );
        self.space();
        for group in 0..2 {
            let scores = (group * 6..group * 6 + 6)
                .map(|i| {
                    let stars = usize::from(app.progress.campaign[i]);
                    format!(
                        "{:02} {}{}",
                        i + 1,
                        "*".repeat(stars),
                        "·".repeat(3 - stars)
                    )
                })
                .collect::<Vec<_>>()
                .join("   ");
            self.center(Heading, &scores);
        }
        self.space();
        self.para(Body,"One wick can end a margin loan. Floor gives the borrower the full term to repay. A default still puts the lot at risk.");
        self.space();
        self.panel(
            "EXPLORE FLOOR",
            vec![
                vec![(
                    Body,
                    "Read the lightpaper and try the loan simulator".into(),
                )],
                vec![(Win, FLOOR.into())],
                vec![],
                vec![(Body, "Challenge a friend to the same daily puzzle".into())],
                vec![(Win, ARCADE.into())],
            ],
        );
        self.controls = "C print card    D daily    B boards    Enter menu".into();
    }

    pub(super) fn dialog(&mut self, app: &App, overlay: Overlay) {
        if self.width >= super::WIDE {
            self.wide_dialog(app, overlay);
            return;
        }
        let board = &app.round.board;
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
            Overlay::Hint => {
                self.rule(&format!(
                    "HINT {} / 3   +   {}",
                    app.round.hints,
                    board.level.title()
                ));
                self.goal(board.objective);
                for (i, hint) in board
                    .hints
                    .iter()
                    .flatten()
                    .take(app.round.hints)
                    .enumerate()
                {
                    self.space();
                    self.para(
                        if i + 1 == app.round.hints { Win } else { Body },
                        &format!("{}   {hint}", i + 1),
                    );
                }
                self.space();
                self.line(
                    Net,
                    if board.level == Level::Practice {
                        "Practice is unscored. Try as many orders as you like."
                    } else {
                        "Two stars are still possible. Try a fresh run for three."
                    },
                );
                self.controls = if app.round.hints < 3 {
                    "H next hint   ? rules   V bill   Enter return"
                } else {
                    "? rules   V bill   Enter return"
                }
                .into();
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
                        vec![(Line, "     $155         └─────────▼─────────┘   LOW".into())],
                    ],
                );
                self.para(Body, "Add the move to the open for the close. Subtract the wick from the lower of those two prices for the low.");
                self.para(Heading,"This day closes up $5. Margin already sold at $158 on the way down. Floor keeps the tokens until repayment.");
                self.gap();
                self.rule("SWAP WHOLE CARDS");
                self.para(Body,"Each close opens the next day. Pick two numbers to swap the moves and their wicks. The price path changes. The final sum stays the same.");
                self.para(Net,"← → inspect a day. Space picks it. U undoes. Enter runs the plan. V shows the exact sale line each day.");
            }
            Some(Desk::Storm | Desk::BuyBack | Desk::Surplus) => {
                self.rule("DUTCH AUCTION   /   ONE LOT");
                self.para(Body,"The ask falls over time. Your limit is the most you will pay per token. Multiply by 100 for the whole lot.");
                self.para(Heading,"◆ marks when the ask reaches your limit. A rival can buy first and wins a tie. Below $30 your bid never fills.");
                self.gap();
                self.waterfall();
            }
            Some(Desk::Credit) => {
                self.rule("BEFORE YOU LEND");
                self.para(Body,"Check that you can buy a put for every token. Then compare what the vault is owed with the money on hand when the lot sells.");
                self.gap();
                self.waterfall();
            }
            Some(Desk::Headroom) => {
                self.rule("SIZE THE LOAN");
                self.para(Body,"A higher strike supports more debt. The full premium comes out of the principal today. The screen quote is only available for a small trade.");
                self.line(Heading, "Repayment cap = 95% x strike x tokens");
                self.line(Heading, "Cash today = principal - full premium");
            }
        }
        self.gap();
        self.rule("SCORING");
        self.line(Body, "*     Solve the puzzle.");
        self.line(
            Body,
            "**    Lowest cost, then fewest swaps, or best desk choice.",
        );
        self.line(Body, "***   Do both on the first attempt without H.");
        self.line(Net, "? and V are free. Practice is unscored.");
        if app.page == Page::Game {
            self.controls = "Enter return   V bill".into();
        }
    }

    fn waterfall(&mut self) {
        self.rule("WHO GETS PAID FIRST");
        self.para(
            Heading,
            "Lot sale + paid put → principal → interest → surplus",
        );
        self.para(Body,"The vault gets principal first, then interest. The borrower gets what is left. Put cash waits for a sale. A late put covers any unpaid vault claim first.");
    }

    fn bill(&mut self, app: &App) {
        let board = &app.round.board;
        self.rule("LOAN DESK   /   SIMULATED USDC");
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
                        "{} tokens at $180   Strike ${}   Premium {}",
                        loan.tokens, loan.strike, loan.premium
                    ),
                );
                self.line(
                    Body,
                    format!(
                        "Principal {}   Interest {}   Cash {}",
                        loan.principal,
                        loan.interest(7),
                        loan.cash()
                    ),
                );
                self.line(
                    Body,
                    format!(
                        "Repay {}   95% repayment cap {}",
                        loan.due(),
                        loan.ceiling()
                    ),
                );
                self.gap();
                if let Phase::Result(Receipt::Path { replay, .. }) = phase
                    && board.level != Level::Practice
                {
                    self.rows.extend(super::comparison::costs(replay));
                    self.line(
                        Body,
                        format!(
                            "Floor cost = {} + {} premium - {} payout",
                            loan.interest(7),
                            loan.premium,
                            loan.payout(replay.price)
                        ),
                    );
                    self.para(Net,"Floor assumes full repayment from separate cash and full put settlement. Lost price moves exclude interest.");
                } else {
                    self.para(Net, "Put payout = 50 x the gap below strike at expiry.");
                    self.para(Net, "Financing cost = interest + premium - put payout.");
                }
                self.para(Body,"Margin sale line = accrued debt / (80% x 50 tokens). No penalty or slippage in this simulation.");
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
                            format!("Premium {}   /   7 days at 10% APR", loan.premium),
                        );
                        self.quote_panel(loan, 8);
                        if let Some(market) = desk.bid_market() {
                            self.line(
                                Body,
                                format!(
                                    "Settled at ${}    Paid put {}",
                                    market.reference, market.put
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
                self.para(Body,"The 5% buffer applies to principal plus interest. Interest rounds up once to a millionth of a dollar.");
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
            "DAY     OPEN    LOW     CLOSE   SALE LINE    MARGIN",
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
                    c.line.to_string()
                ),
            );
        }
    }
}

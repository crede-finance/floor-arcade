//! Worked examples never inspect a solution or the player's future candles.
//! Hints share the illustration, but only H reveals a clue.
use super::*;
use floor_engine::{Board, LEVELS};

impl Sheet {
    pub(super) fn field_guide(&mut self, app: &App, hints: bool) {
        let selected;
        let board = match app.page {
            Page::Game => &app.round.board,
            page => {
                let level = if let Page::Boards(i) = page {
                    LEVELS[i]
                } else {
                    Level::Practice
                };
                selected = level.board(0);
                &selected
            }
        };
        let playing = app.page == Page::Game;
        let level = board.level;
        let name = if playing {
            board_name(app)
        } else {
            level.title().to_string()
        };
        let strike = matches!(&board.puzzle, Puzzle::Path(t) if t.loans.len() > 1)
            && (!playing || matches!(app.round.phase, Phase::Choose(_)));
        let mode = match board.puzzle {
            Puzzle::Path(_) if strike => "STRIKE + SWAP",
            Puzzle::Path(_) => "READ A WICK",
            Puzzle::Decision(Desk::Storm | Desk::BuyBack | Desk::Surplus) => "DUTCH AUCTION",
            Puzzle::Decision(Desk::Credit) => "FUND A LOAN",
            Puzzle::Decision(Desk::Headroom) => "SIZE A LOAN",
        };
        if hints {
            self.caption(
                "HINT",
                name,
                format!(
                    "CLUE {} OF 3   /   {}",
                    app.round.hints,
                    level.role().label()
                ),
            );
        } else {
            self.caption(
                "FIELD GUIDE",
                name,
                format!("{mode}   /   FREE   /   NO SOLUTIONS"),
            );
        }
        let wick = matches!(board.puzzle, Puzzle::Path(_)) && !strike;
        self.spread(None, |l, r| {
            match board.puzzle {
                Puzzle::Path(_) if strike => l.put_example(),
                Puzzle::Path(_) => l.wick_example(!hints && app.shallow_wick),
                Puzzle::Decision(Desk::Credit) => l.cover_example(),
                Puzzle::Decision(Desk::Headroom) => l.cap_example(),
                Puzzle::Decision(desk) => l.bid_example(desk),
            }
            if hints {
                r.clues(board, app.round.hints);
                return;
            }
            match board.puzzle {
                Puzzle::Path(_) => r.path_rules(board, strike, app.shallow_wick),
                Puzzle::Decision(Desk::Credit) => {
                    r.section("AFTER DEFAULT", "IF FUNDED");
                    r.space();
                    r.events(&[
                        ("+6h", "Grace ends", "An unpaid loan goes into default."),
                        (
                            "Past +24h",
                            "The put is still unpaid",
                            "The auction can open against the strike.",
                        ),
                        (
                            "~ +30h",
                            "The lot sells in this scenario",
                            "Only available cash can pay the vault at sale.",
                        ),
                        (
                            "LATER",
                            "If the put pays",
                            "Pay the remaining vault claim before returning any surplus.",
                        ),
                    ]);
                }
                Puzzle::Decision(Desk::Headroom) => r.cash_example(),
                Puzzle::Decision(desk) => r.payout_order(desk),
            }
        });
        if hints {
            let note = if level == Level::Practice {
                "Practice is unscored. Try as many orders as you like."
            } else {
                "Two stars are still possible. Start a fresh run for three."
            };
            self.end_note(note, format!("HINTS USED   {} / 3", app.round.hints));
            let more = if app.round.hints < 3 {
                "[H] next hint    "
            } else {
                ""
            };
            self.controls = format!("{more}[ENTER] return    [?] field guide    [V] loan desk");
            return;
        }
        if level == Level::Practice {
            self.end_note(
                "At the sale line, the debt equals 80% of the collateral value.",
                "PRACTICE   /   UNSCORED",
            );
        } else {
            self.scoring_key(board);
        }
        let example = if wick {
            "[↑↓] change example wick    "
        } else {
            ""
        };
        let desk = if playing { "    [V] loan desk" } else { "" };
        let hint = if playing && app.round.score().is_none() {
            "    [H] hint"
        } else {
            ""
        };
        let note = if playing { "    ? and V are free." } else { "" };
        self.controls = format!("{example}[ENTER] return{desk}{hint}{note}");
    }

    fn scoring_key(&mut self, board: &Board) {
        let goal = match board.puzzle {
            Puzzle::Path(_) => "Lowest cost, then fewest swaps",
            Puzzle::Decision(Desk::Headroom) => "Lowest cost at the cash target",
            Puzzle::Decision(Desk::Credit) => "Meet the full funding goal",
            Puzzle::Decision(_) => "Meet the full auction goal",
        };
        self.rows.push(vec![
            (Logo, "*  ".into()),
            (Body, "Solve        ".into()),
            (Logo, "* *   ".into()),
            (Body, format!("{goal:<40}")),
            (Logo, "* * *   ".into()),
            (Body, "Do both first try without a hint".into()),
        ]);
    }

    fn clues(&mut self, board: &Board, count: usize) {
        self.section("YOUR GOAL", "REVEAL ONE AT A TIME");
        self.space();
        self.para(Bright, board.objective);
        for (i, hint) in board.hints.iter().flatten().enumerate() {
            self.pad_to(5 + 5 * i);
            if i < count {
                self.line(Selected, format!(" HINT {} ", i + 1));
                self.para(if i + 1 == count { Bright } else { Body }, hint);
            } else {
                self.line(Ghost, "─".repeat(self.width));
                let next = if i == count {
                    "[H] reveal next clue"
                } else {
                    "Hidden"
                };
                self.line(Dim, format!("HINT {}   /   {next}", i + 1));
            }
        }
    }

    fn wick_example(&mut self, safe: bool) {
        let wick = if safe { 20 } else { 25 };
        self.section(
            "ONE DAY   /   EXAMPLE",
            format!("MOVE +$5    WICK ↓${wick}"),
        );
        self.space();
        // Keep the open, close and line in exactly the same cells. Only the
        // bottom leg moves when the learner changes the depth of the wick.
        let mut path = plot::Diagram::new(self.width, 12);
        let (a, b) = (15, self.width - 15);
        let low = if safe { 5 } else { 10 };
        path.label(
            0,
            7,
            Line,
            &format!("$158 {} SALE LINE", "┄".repeat(self.width - 15)),
        );
        path.label(0, 2, Heading, "$180 OPEN ");
        path.label(10, 2, Up, "─────┐");
        path.label(b, 0, Up, "┌──◆");
        path.label(self.width - 10, 0, Bright, "CLOSE $185");
        for y in 1..low {
            path.dot(b, y, Up, if y == 7 { '┼' } else { '│' });
            if y > 2 {
                path.dot(a, y, Bright, '│');
            }
        }
        if !safe {
            path.dot(a, 7, Selected, 'X');
        }
        let mid = (a + b) / 2;
        path.label(a, low, Bright, &format!("└{}▼", "─".repeat(mid - a - 1)));
        path.label(mid + 1, low, Up, &format!("{}┘", "─".repeat(b - mid - 1)));
        path.label(mid - 4, low + 1, Bright, &format!("LOW ${}", 180 - wick));
        self.rows.extend(path.rows());
        self.separator();
        let held = "Held all 50 tokens through the low";
        self.total(
            "MARGIN",
            if safe {
                held
            } else {
                "X   Sold at $158 on the way down"
            },
            if safe { Win } else { Alert },
        );
        self.total("FLOOR", held, Win);
        self.space();
        self.line(
            Heading,
            if safe {
                "A $160 low clears the sale line by $2."
            } else {
                "The close comes too late to undo a margin sale."
            },
        );
    }

    fn path_rules(&mut self, board: &Board, strike: bool, safe: bool) {
        self.section("YOUR GOAL", board.level.role().label());
        self.space();
        self.para(Bright, board.objective);
        self.pad_to(5);
        self.separator();
        if strike {
            self.section("WHY THE STRIKE MATTERS", "BEFORE LOCK");
            self.space();
            let explanation = if board.level == Level::Squeeze {
                "A higher premium requires more principal to keep cash fixed. More debt raises the margin sale line."
            } else {
                "At fixed principal, each dollar of extra premium reduces the cash you can take today."
            };
            self.para(Body, explanation);
            self.space();
            self.para(
                Body,
                "The put pays only below the strike. Subtract the payout from \
                 interest plus premium to get financing cost.",
            );
            self.pad_to(14);
            self.separator();
            self.line(Body, "1–3         Compare quotes before you lock.");
            self.line(Body, "ENTER       Lock the quote and see the week.");
            self.line(Body, "SPACE       Pick two days to swap.");
            self.line(Body, "U           Undo a swap.");
        } else {
            self.section("FOLLOW THE PRICES", "OPEN → LOW → CLOSE");
            self.space();
            self.amount("Close     $180 + $5", "$185");
            self.amount(
                if safe {
                    "Low       $180 − $20"
                } else {
                    "Low       $180 − $25"
                },
                if safe { "$160" } else { "$155" },
            );
            self.space();
            self.para(
                Body,
                "Subtract the wick from the lower of open and close. A low on or \
                 below the line triggers a sale.",
            );
            self.separator();
            for (key, instruction) in [
                ("← →", "Inspect a day for free."),
                ("SPACE", "Pick it, then preview another day."),
                ("SPACE", "Swap both moves with their wicks."),
                ("U", "Undo the swap."),
                ("ENTER", "Replay the week."),
            ] {
                self.rows.push(vec![
                    (Net, format!("{key:<12}")),
                    (Body, instruction.into()),
                ]);
            }
        }
    }

    fn put_example(&mut self) {
        self.section("ONE PUT PER TOKEN", "EXAMPLE   /   50 TOKENS");
        self.space();
        self.amount("Strike   $170", "Premium   $80");
        self.space();
        self.line(Net, "PAYOUT");
        self.space();
        for row in [
            "$200    ◆──┐",
            "           └───┐",
            "               └───┐",
            "$100               └───┐",
            "                       └───┐",
            "                           └───┐",
        ] {
            self.line(Up, row);
        }
        self.line(Line, "  $0    ───────────────────────◆────────────────────");
        self.line(Net, "       $166       $168       $170              $174");
        self.section("", "EXPIRY PRICE");
        self.separator();
        self.space();
        self.total("If the token closes at $168", "50 × $2 = $100", Bright);
        self.line(Win, "The payout exceeds the $80 premium by $20.");
    }

    fn bid_example(&mut self, desk: Desk) {
        self.section("THE BUYER", "ONE LOT   /   100 TOKENS");
        self.space();
        self.line(Body, "The ask falls until a buyer takes the whole lot.");
        self.space();
        self.ask_steps(desk.bid_market().unwrap(), 7);
        self.space();
        self.separator();
        self.para(
            Body,
            "Your limit is the most you will pay per token. Multiply by 100 for the entire lot.",
        );
        self.space();
        self.para(
            Bright,
            "A rival can wait too. A tie goes to the rival in this puzzle.",
        );
    }

    fn payout_order(&mut self, desk: Desk) {
        self.section("THE VAULT", "AFTER DEFAULT");
        self.space();
        let explanation = if desk == Desk::BuyBack {
            "You have six hours after expiry to repay. After default another buyer can take your tokens."
        } else {
            "The borrower missed the six-hour grace period. The paid put stays locked until a sale."
        };
        self.para(Body, explanation);
        self.space();
        self.events(&[
            (
                "SALE",
                "Pool the cash",
                "Add the lot price and the paid put.",
            ),
            (
                "VAULT",
                "Repay principal first",
                "Only a gap here is principal loss.",
            ),
            (
                "VAULT",
                "Then pay interest",
                "Track missed interest separately.",
            ),
            (
                "BORROWER",
                "Return any surplus",
                "The vault keeps only what it is owed.",
            ),
        ]);
    }

    fn cover_example(&mut self) {
        self.section("BEFORE FUNDING", "FULL POSITION REQUIRED");
        self.space();
        self.para(
            Bright,
            "A loan against 100 tokens needs 100 puts. Count how many you can actually buy.",
        );
        self.space();
        self.space();
        self.section("Example A", "40 / 100 puts");
        self.meter((self.width * 4 + 5) / 10, Up, Dim);
        self.line(Alert, "60 puts missing. Funding stops here.");
        self.space();
        self.space();
        self.section("Example B", "100 / 100 puts");
        self.meter(self.width, Up, Dim);
        self.line(Win, "Fully covered. Check repayment next.");
        self.space();
        self.separator();
        self.space();
        self.para(
            Body,
            "Even a fully covered loan can leave the vault short if the payout arrives late.",
        );
    }

    fn cap_example(&mut self) {
        self.section("HOW MUCH CAN I BORROW?", "WORKED EXAMPLE");
        self.space();
        self.line(Heading, "100 tokens × $80 strike");
        self.space();
        self.cap_bar(Money::dollars(8000), Money::dollars(7600));
        self.space();
        self.separator();
        self.space();
        self.amount("Principal", "$7,585.45");
        self.amount("+ 7 days of interest at 10% APR", "$14.55");
        self.space();
        self.total("MAXIMUM DUE", "$7,600.00", Bright);
        self.space();
        self.para(
            Body,
            "The 5% buffer limits principal plus interest. It stays outside the loan.",
        );
    }
    fn cash_example(&mut self) {
        self.section("HOW MUCH CAN I SPEND?", "FULL POSITION");
        self.space();
        self.para(
            Bright,
            "The screen shows a small trade. Budget for enough puts to cover all 100 tokens.",
        );
        self.space();
        self.space();
        self.amount("Principal", "$7,585.45");
        self.amount("− Full premium", "$100.00");
        self.separator();
        self.total("CASH TODAY", "$7,485.45", Win);
        self.space();
        self.separator();
        self.space();
        self.para(
            Body,
            "A higher strike can support more debt. If the full premium rises \
             faster, you take home less cash.",
        );
        self.space();
        self.para(
            Net,
            "At expiry, financing cost is interest plus premium minus the put payout.",
        );
    }
}

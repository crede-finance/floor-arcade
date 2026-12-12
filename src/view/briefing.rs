//! Both wide menus introduce the same decision. A short prompt fits under the
//! home preview, while the campaign map has room to explain the rules.
use super::{Ink::*, Sheet, aligned};
use floor_engine::{Board, Desk, Level, Outlook, Puzzle};

fn format_label(board: &Board) -> &'static str {
    match &board.puzzle {
        Puzzle::Path(tape) => match tape.outlook() {
            None => "SWAP DAYS",
            Some(Outlook::Forecast { .. }) => "STRIKE + SWAP",
            Some(Outlook::Bell { .. }) => "TWO ENDINGS",
        },
        Puzzle::Decision(desk) => match desk {
            Desk::Storm | Desk::Surplus => "DUTCH AUCTION",
            Desk::BuyBack => "REPAY OR DEFAULT",
            Desk::Credit => "FUND A LOAN",
            Desk::Headroom => "SIZE A LOAN",
        },
    }
}

fn allowance(board: &Board) -> String {
    match &board.puzzle {
        Puzzle::Path(tape) => {
            let quotes = if tape.loans.len() > 1 {
                format!("{} STRIKES   /   ", tape.loans.len())
            } else {
                String::new()
            };
            let pairs = tape.max_swaps;
            let unit = if pairs == 1 { "SWAP" } else { "SWAPS" };
            format!("{quotes}{pairs} {unit}")
        }
        Puzzle::Decision(desk) => match desk {
            Desk::Storm | Desk::Surplus => "1 BID   /   WHOLE LOT".into(),
            Desk::BuyBack => "6 HOURS OF GRACE".into(),
            Desk::Credit => format!("{} REQUESTS", desk.choices().len()),
            Desk::Headroom => format!("{} QUOTES", desk.choices().len()),
        },
    }
}

// Use the extra room to spell out what "save margin" and "cover" mean
// before the player has seen either loan's ledger.
fn objective(board: &Board) -> &'static str {
    use Level::*;
    match board.level {
        Bounce => "Force a margin sale, then close above the line that same day.",
        Gap => "Keep the margin loan open while the Floor put pays $100.",
        Squeeze => {
            "Keep the margin loan open. Take $6,250 today and collect at least $100 from the put."
        }
        House => "Keep the margin loan open. Get a put payout smaller than its premium.",
        Double => "Keep the margin loan through both dips in two swaps.",
        BuyBack => "Keep 100 tokens for a net outlay of $5,000 or less.",
        Credit => "Fund a loan the auction alone can repay in full.",
        Headroom => "Take at least $8,250 today. Minimize financing cost at expiry.",
        Futures => "Avoid a sale. Take $6,180+ today. Minimize financing cost at the bell.",
        Bell => "Avoid a sale. Take $6,180+ today. Get $100+ from the put at the lower bell.",
        Practice | Storm | Surplus => board.objective,
    }
}

fn prompt(level: Level) -> &'static str {
    use Level::*;
    match level {
        Practice | Bounce | Gap => "Swap one pair. The wick travels with its card.",
        Double => "Swap up to two pairs. Both wicks travel with their cards.",
        Squeeze | House | Futures | Bell => "Lock your strike before the week appears.",
        Storm | Surplus => "The borrower defaulted. Bid for all 100 tokens.",
        BuyBack => "Repay in grace or risk buying the tokens back at auction.",
        Credit => "Check put availability and the vault's recovery.",
        Headroom => "Compare the premium for the entire position.",
    }
}

fn instructions(level: Level) -> &'static str {
    use Level::*;
    match level {
        Practice => "Swap two of the three days. Keep every low above the line to save the loan.",
        Bounce => {
            "Play the villain. Swap two day cards. The wick moves with its card, and the first low to touch the line sells all 50 tokens."
        }
        Gap => {
            "Swap two days to protect the borrower. The order changes the lows, but all seven moves still add up to the same close."
        }
        Squeeze => {
            "Lock a strike before you see the week. A bigger premium means more debt to deliver the same cash. Then swap up to two pairs."
        }
        House => {
            "Choose your strike before the week appears. Each dollar below it at expiry pays $50. Then swap up to two pairs."
        }
        Double => {
            "You can swap up to two pairs before replay. Both wicks travel with their cards. A single touch ends the margin loan."
        }
        Storm => {
            "The borrower defaulted after 6 hours of grace. Set a bid limit for all 100 tokens. Other buyers can wait for a lower price too."
        }
        BuyBack => {
            "Repay during grace or let the loan default. If you bid to buy the tokens back, another buyer may take the whole lot first."
        }
        Surplus => {
            "After default, buy all 100 tokens in one bid. The put stays locked until a sale. The borrower gets what is left after the vault is paid."
        }
        Credit => {
            "The borrower defaults and the put is late. Check how many puts are available. Can the auction cover principal and interest?"
        }
        Headroom => {
            "Compare quotes for 100 puts. The screen shows a small trade. What matters for cash today is the premium for the entire position."
        }
        Futures => {
            "Choose a strike and swap up to two pairs. Both endings must be safe. Only the revealed price determines your financing cost."
        }
        Bell => {
            "Lock a strike, then swap up to two pairs. Both endings must be safe. The lower price tests cover. The actual bell sets the cost."
        }
    }
}

impl Sheet {
    pub(super) fn home_brief(&mut self, board: &Board, daily: bool) {
        let title = board.level.title().to_uppercase();
        let (label, kind) = if daily {
            (title, "DAILY CHALLENGE")
        } else {
            (
                format!("{:02}  {title}", board.level.number().unwrap()),
                format_label(board),
            )
        };
        self.split((Selected, format!(" {label} ")), (Net, kind.into()));
        self.space_at(13);
        self.para(Heading, objective(board));
        self.pad_to(if self.height == 12 { 3 } else { 4 });
        self.preview_diagram(&board.puzzle);
        self.space_at(14);
        self.line(Bright, prompt(board.level));
    }

    pub(super) fn board_brief(&mut self, board: &Board) {
        let mut title = vec![(Selected, format!(" {:02} ", board.level.number().unwrap()))];
        title.extend(aligned(
            self.width - 4,
            (Heading, format!("  {}", board.level.title().to_uppercase())),
            (Net, format_label(board).into()),
        ));
        self.rows.push(title);
        self.space_at(18);

        let mut goal = Sheet {
            width: self.width - 6,
            ..Sheet::default()
        };
        goal.para(Bright, objective(board));
        for (i, mut row) in goal.rows.into_iter().enumerate() {
            row.insert(0, (Net, if i == 0 { "GOAL  " } else { "      " }.into()));
            self.rows.push(row);
        }
        self.pad_to(3 + usize::from(self.height >= 18) + usize::from(self.height >= 20));
        let terms = self.preview_diagram(&board.puzzle);
        self.space_at(21);
        self.rows.push(terms);
        self.board_footer();
        self.split((Heading, "YOUR MOVE".into()), (Net, allowance(board)));
        self.space_at(19);
        self.para(Body, instructions(board.level));
        self.pad_to(self.height);
    }
}

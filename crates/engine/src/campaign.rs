use crate::{Desk, Finish, Goal, Money, Tape};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Rescue,
    Villain,
    Floor,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rescue => "SAVE MARGIN",
            Self::Villain => "PLAY THE VILLAIN",
            Self::Floor => "INSIDE FLOOR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Practice,
    Bounce,
    Gap,
    Squeeze,
    House,
    Double,
    Storm,
    BuyBack,
    Surplus,
    Credit,
    Headroom,
    Futures,
    Bell,
}

/// Campaign order doubles as the saved star index. Reordering it requires
/// migrating existing profiles. Practice and UTC challenges score separately.
pub const LEVELS: [Level; 12] = [
    Level::Bounce,
    Level::Gap,
    Level::Squeeze,
    Level::House,
    Level::Double,
    Level::Storm,
    Level::BuyBack,
    Level::Surplus,
    Level::Credit,
    Level::Headroom,
    Level::Futures,
    Level::Bell,
];

#[derive(Debug, Clone)]
pub enum Puzzle {
    Path(Tape),
    Decision(Desk),
}

#[derive(Debug, Clone)]
pub struct Board {
    pub level: Level,
    pub puzzle: Puzzle,
    pub objective: &'static str,
    pub brief: &'static str,
    pub hints: [&'static str; 3],
    pub lesson: &'static str,
}

impl Level {
    pub fn number(self) -> Option<usize> {
        LEVELS.iter().position(|&x| x == self).map(|i| i + 1)
    }
    pub fn role(self) -> Role {
        use Level::*;
        match self {
            Practice | Gap | Double => Role::Rescue,
            Bounce | Surplus => Role::Villain,
            Squeeze | House | Storm | BuyBack | Credit | Headroom | Futures | Bell => Role::Floor,
        }
    }

    pub fn title(self) -> &'static str {
        use Level::*;
        match self {
            Practice => "First Steps",
            Bounce => "Steal the Bounce",
            Gap => "Thread the Gap",
            Squeeze => "The Squeeze",
            House => "The House Edge",
            Double => "Double Dip",
            Storm => "Perfect Storm",
            BuyBack => "Walk Away?",
            Surplus => "Buyer's Revenge",
            Credit => "Credit Committee",
            Headroom => "Headroom",
            Futures => "Two Futures",
            Bell => "Closing Bell",
        }
    }

    /// Pick the ending once. The seed can come from a date or a test fixture.
    /// Clients may show both possible prints before locking, never the chosen one.
    pub fn board(self, seed: u32) -> Board {
        use Level::*;
        use Puzzle::{Decision, Path};
        let price = |goal, cards: &[(i32, i32)]| Path(Tape::new(goal, cards));
        let (puzzle, objective, brief, hints, lesson) = match self {
            Practice => (
                price(Goal::Practice, &[(-8, 0), (6, 15), (-3, 0)]),
                "Keep every low above the sale line to save the loan.",
                "At 80% loan-to-value, margin sells your 50 tokens. A low alone can trigger it. Floor lets you wait until repayment.",
                [
                    "Follow the day with the smallest LOW. Which move came just before it?",
                    "A loss lowers the start of the next day. A gain lifts it.",
                    "A dip is safer near the $180 start than after a loss.",
                ],
                "Margin survived the dip. The same three moves still ended at $175.",
            ),
            Bounce => (
                price(
                    Goal::Bounce,
                    &[(12, 0), (4, 0), (-6, 0), (6, 22), (-10, 0), (-4, 0), (8, 0)],
                ),
                "Force margin to sell. Close above the line that day.",
                "You are the villain. Force the first low through the 80% sale line on a day that recovers before the close.",
                [
                    "A gain can hide a sharp dip. Compare LOW and CLOSE.",
                    "Only a move with a wick can dip below both open and close.",
                    "Lower the start of the dip without forcing an earlier sale.",
                ],
                "Margin lost the rebound. Floor kept the tokens through expiry without needing a put payout.",
            ),
            Gap => (
                price(
                    Goal::Hold,
                    &[
                        (-12, 0),
                        (-9, 6),
                        (-6, 0),
                        (12, 0),
                        (-2, 0),
                        (7, 0),
                        (-10, 0),
                    ],
                ),
                "Save margin while the $162 Floor put pays $100.",
                "Keep every low above the line. A put pays 50 times the amount that the last price falls below the strike.",
                [
                    "Look for the first dangerous cluster of losses.",
                    "A swap cannot change the sum of all moves.",
                    "Bring a gain forward to cushion the early lows.",
                ],
                "Margin survived. Floor paid $2 per token even though no sale occurred.",
            ),
            Squeeze => (
                price(
                    Goal::Cover {
                        minimum: Money::dollars(100),
                    },
                    &[
                        (5, 0),
                        (14, 0),
                        (-14, 0),
                        (-17, 0),
                        (9, 0),
                        (-5, 0),
                        (-12, 6),
                    ],
                ),
                "Keep margin. Take $6250 now. Collect $100+ from the put.",
                "Borrow enough to net $6250. The premium raises principal and the matching margin sale line. Forecast $158 to $174.",
                [
                    "The same cash can require more debt with a bigger premium.",
                    "Each $1 below strike pays $50. Count the premium only once.",
                    "Check the last wick against the sale line of your chosen loan.",
                ],
                "Matching cash changes debt. A higher strike can cut financing cost but leave less room above the line.",
            ),
            House => (
                price(
                    Goal::UnderwaterPremium,
                    &[
                        (-16, 0),
                        (-10, 0),
                        (13, 20),
                        (-8, 0),
                        (-12, 0),
                        (9, 0),
                        (14, 0),
                    ],
                ),
                "Save margin. Get a payout smaller than the premium.",
                "Find insurance that pays yet still costs money. Forecast $165 to $175. A $1 gap pays $50.",
                [
                    "A put above the last price pays. A put below it expires unused.",
                    "Divide the premium by 50 to find the break-even gap.",
                    "Rescue the first group of losses before the wick hits.",
                ],
                "The put paid $50 against a $119.46 premium. Floor cost $69.46 more than holding margin.",
            ),
            Double => {
                let mut tape = Tape::new(
                    Goal::Hold,
                    &[
                        (-5, 0),
                        (4, 0),
                        (-9, 0),
                        (-14, 0),
                        (7, 5),
                        (16, 0),
                        (-18, 16),
                    ],
                );
                tape.max_swaps = 2;
                (
                    Path(tape),
                    "Save margin through both dips in two swaps.",
                    "A borrower needs the tokens intact. Reorder up to two pairs before replay. Both wicks travel with their moves.",
                    [
                        "Find the lowest day. How high must it open to survive?",
                        "One strong day may need to protect two separate dips.",
                        "Use one swap to build a peak and one to move the deepest dip.",
                    ],
                    "Two changes rescued the path. Floor required neither.",
                )
            }
            Storm => (
                Decision(Desk::Storm),
                "Cost the vault exactly $700 of principal.",
                "The borrower defaulted after 6h of grace. Bid for all 100 tokens in a Dutch auction. Buyers can wait.",
                [
                    "The put covers the stock at expiry. The lot can sell for less.",
                    "Ignore missed interest when calculating lost principal.",
                    "Subtract the put from target recovery before dividing by 100.",
                ],
                "The $1200 sale discount used $500 of cushion and cost the vault $700 of principal.",
            ),
            BuyBack => (
                Decision(Desk::BuyBack),
                "Keep 100 tokens for a net outlay of $5000 or less.",
                "You have 6h after expiry to repay. Otherwise you default and may compete in a Dutch auction. A rival waits at $47.",
                [
                    "Repayment needs the full bill up front. Claim the put afterward.",
                    "Walking away gives up the tokens. Winning the lot gets them back.",
                    "Outbid the rival without spending more than your budget.",
                ],
                "Default and rebuy saved money here at the vault's expense. A stronger rival could take the tokens.",
            ),
            Surplus => (
                Decision(Desk::Surplus),
                "Pay the vault in full. Leave the borrower $0 surplus.",
                "The borrower defaulted after 6h of grace. Bid as little as possible in the Dutch auction while covering the bill.",
                [
                    "The vault receives principal first, then interest.",
                    "Every dollar left over belongs to the borrower.",
                    "Subtract the put from the total due. Divide by 100 tokens.",
                ],
                "The discount consumed the borrower's surplus. Any lower sale would hurt the vault.",
            ),
            Credit => (
                Decision(Desk::Credit),
                "Fund a loan the sale alone can repay in full.",
                "You are the lender. The borrower defaults and the put is late. A buyer waits at $45 through a 6h Dutch auction.",
                [
                    "A screen quote needs executable coverage for the entire lot.",
                    "With no settlement the auction opens against the strike after the deadline.",
                    "Compare 100 times the buyer limit with principal plus interest.",
                ],
                "Size and timing matter. A late put first fills the vault's remaining claim, then pays the borrower.",
            ),
            Headroom => (
                Decision(Desk::Headroom),
                "Get $8250+ today. Minimize financing cost at expiry.",
                "Pledge 100 tokens at $100. The 5% buffer caps principal plus interest at 95% of strike value. Forecast $82 to $99.",
                [
                    "The cap includes the entire week's interest.",
                    "Use the premium for 100 puts. The screen only prices a small fill.",
                    "A higher strike can raise principal and still leave less cash.",
                ],
                "Compare cash after the full premium. A bigger loan need not deliver more spendable cash.",
            ),
            Futures | Bell => {
                let (low, high, protection, cards) = if self == Futures {
                    (
                        158,
                        174,
                        0,
                        [
                            (9, 0),
                            (-7, 0),
                            (4, 0),
                            (-15, 17),
                            (12, 0),
                            (-10, 0),
                            (-8, 0),
                        ],
                    )
                } else {
                    (
                        159,
                        170,
                        100,
                        [
                            (-3, 0),
                            (-5, 0),
                            (11, 0),
                            (10, 0),
                            (-18, 0),
                            (-15, 14),
                            (4, 0),
                        ],
                    )
                };
                let mut tape = Tape::new(
                    Goal::Hedge {
                        cash: Money::dollars(6180),
                        protection: Money::dollars(protection),
                    },
                    &cards,
                );
                tape.finish = Finish::Bell {
                    low,
                    high,
                    actual: if seed.is_multiple_of(2) { low } else { high },
                };
                (
                    Path(tape),
                    if self == Bell {
                        "Keep margin. $6180+ cash. Cover $100+ at the low bell."
                    } else {
                        "Keep margin and $6180+ cash. Minimize actual cost."
                    },
                    "One last print follows day 7. Both endings must be safe. Only the revealed ending determines financing cost.",
                    [
                        "Check both possible endings before committing.",
                        "A higher final price helps the tokens but pays less on the put.",
                        "The low ending tests cover. The high ending tests the premium.",
                    ],
                    "The bell set the payout. A low financing cost can still come with a loss on the tokens.",
                )
            }
        };
        Board {
            level: self,
            puzzle,
            objective,
            brief,
            hints,
            lesson,
        }
    }
}

/// A UTC day number is the entire challenge key. No host RNG or clock is involved.
pub fn daily(day: u32) -> Board {
    let level = if day.is_multiple_of(2) {
        Level::Bell
    } else {
        Level::Futures
    };
    let mut state = day.wrapping_mul(2654435761);
    let mut board = level.board(state >> 31);
    let Puzzle::Path(tape) = &mut board.puzzle else {
        unreachable!()
    };
    let base = tape.cards.clone();
    // Vary the disclosed risk as well as the path. Every low supports the $162 cover.
    let low = 158 + (state % 3) as i32;
    let high = 170 + ((state >> 8) % 6) as i32;
    tape.finish = Finish::Bell {
        low,
        high,
        actual: if state >> 31 == 0 { low } else { high },
    };
    for _ in 0..32 {
        for i in (1..base.len()).rev() {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            tape.cards.swap(i, (state as usize) % (i + 1));
        }
        if tape.play(0, &[]).is_some_and(|r| r.sale.is_some())
            && tape
                .pairs()
                .filter(|&pair| tape.play(1, &[pair]).is_some_and(|r| r.miss.is_none()))
                .take(2)
                .count()
                == 2
        {
            return board;
        }
    }
    tape.cards = base;
    board
}

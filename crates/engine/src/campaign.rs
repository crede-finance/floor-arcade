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

impl Puzzle {
    /// Original zero-based row numbers, so shortcuts stay stable when a
    /// quote or bid is unavailable. The hidden path and bell are irrelevant.
    pub fn available_choices(&self) -> Vec<usize> {
        match self {
            Self::Path(tape) => tape
                .loans
                .iter()
                .enumerate()
                .filter_map(|(i, loan)| loan.eligible().then_some(i))
                .collect(),
            Self::Decision(desk) => desk.available_choices(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Board {
    pub level: Level,
    pub puzzle: Puzzle,
    pub objective: &'static str,
    pub brief: &'static str,
    pub hints: Option<[&'static str; 2]>,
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

    pub fn slug(self) -> String {
        self.title()
            .trim_end_matches('?')
            .to_ascii_lowercase()
            .replace(' ', "-")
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
            Surplus => "Paid in Full",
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
                "Swap two days to keep your tokens.",
                "Swap the order of two days. The gain or loss travels with the day.",
                Some([
                    "Day 2 drops to $157. The sale line is $157.59.",
                    "Day 1 loses $8 just before it. Put the day that gains $6 first.",
                ]),
                "The ordinary loan survived the dip. The same three moves still ended at $175.",
            ),
            Bounce => (
                price(
                    Goal::Bounce,
                    &[(12, 0), (4, 0), (-6, 0), (6, 22), (-10, 0), (-4, 0), (8, 0)],
                ),
                "Trigger an early sale on a day that recovers.",
                "As the trader, make the ordinary loan sell on a day that recovers. This is separate from a Floor loan.",
                Some([
                    "Day 4 dips, then recovers. Its lowest price of $168 is $10.33 above the line.",
                    "Start day 4 at least $11 lower. Put a losing day in place of day 1, which gains $12.",
                ]),
                "The borrower missed the recovery after the ordinary loan sold the tokens.",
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
                "Keep your tokens through the early dips.",
                "Keep each day above the sale line. A put pays 50 times the gap below the put strike at the final price.",
                Some([
                    "Day 2 drops to $153. The sale line is $157.59.",
                    "Days 1 to 3 all lose. Move the $12 gain on day 4 to the front.",
                ]),
                "The ordinary loan survived. Floor paid $2 per token even though no sale occurred.",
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
                "Keep your tokens and get at least $100 from the put.",
                "Receive $6,250 today. The put cost raises the amount borrowed and the sale line. Forecast $158 to $174.",
                Some([
                    "The forecast is $158 to $174. A $153 put pays nothing in that range.",
                    "At $158 the $171 put pays $650 and costs $119.46.",
                ]),
                "Matching cash changes debt. A higher put strike can cut your cost but leave less room above the line.",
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
                "Keep your tokens. Get a payment below the put cost.",
                "Find insurance that pays yet still costs money. Forecast $165 to $175. A $1 gap pays $50.",
                Some([
                    "The forecast is $165 to $175. Only a put strike above the final price pays.",
                    "$153 and $162 can never pay.",
                ]),
                "The put paid $50 against a $119.46 put cost. You paid $69.46 for protection after that payment.",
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
                    "Keep your tokens through both dips in two swaps.",
                    "A borrower needs the tokens intact. Reorder up to two pairs before replay. Both wicks travel with their moves.",
                    Some([
                        "Days 4, 5 and 7 all fall below the line.",
                        "Put the biggest gain (day 6) first. Then move day 7 to where the price is highest.",
                    ]),
                    "Two changes rescued the path. Floor required neither.",
                )
            }
            Storm => (
                Decision(Desk::Storm),
                "Which sale price costs you exactly $700 of the $8,500 you lent?",
                "The borrower missed repayment. Pick a sale price for all 100 tokens.",
                Some([
                    "The put already paid $3,000 of the $8,500 loan. The sale pays the rest.",
                    "$8,500 - $3,000 - $700 loss = $4,800 from the sale.",
                ]),
                "The sale and put left you $700 below what you lent.",
            ),
            BuyBack => (
                Decision(Desk::BuyBack),
                "Keep 100 tokens and spend at most $5,000.",
                "You have 6h after expiry to repay. Otherwise you default and may compete in a Dutch auction. A rival waits at $47.",
                Some([
                    "Repaying costs $8,516.30 - $3,000 = $5,516.30. That is over $5,000.",
                    "Bid above the rival's $47, but at most $5,000 / 100 = $50.",
                ]),
                "Buying back saved you money at the lender's expense. A stronger rival could take the tokens.",
            ),
            Surplus => (
                Decision(Desk::Surplus),
                "Which sale price repays you in full with nothing left over?",
                "The borrower missed repayment. Find the exact price that repays your loan with interest.",
                Some([
                    "The lender is owed $8,400. The put paid $3,000.",
                    "The sale must bring exactly $5,400.",
                ]),
                "You were repaid exactly. A lower price would leave you unpaid.",
            ),
            Credit => (
                Decision(Desk::Credit),
                "Fund a loan the sale alone can repay in full.",
                "The borrower defaults and the put is late. A dealer waits at $45 through a 6h Dutch auction.",
                Some([
                    "The put is late. Only the sale can repay you: 100 x $45 = $4,500.",
                    "Find a loan with at most $4,500 due and all 100 puts available.",
                ]),
                "The sale alone repaid you. A late put goes to the borrower here.",
            ),
            Headroom => (
                Decision(Desk::Headroom),
                "Get at least $8,250 today. Pay as little as possible.",
                "Pledge 100 tokens at $100. The 5% buffer caps the amount borrowed plus interest at 95% of the put strike value. Forecast $82 to $99.",
                Some([
                    "Offer 1 gives you $7,994.54. You need $8,250.",
                    "The $95 put costs $550.91 more, with interest, and can pay at most $500 more.",
                ]),
                "A bigger loan can leave less cash after the put cost.",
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
                if self == Bell {
                    tape.loans[2].premium = Money::dollars(300);
                }
                let draw = if self == Bell {
                    seed.wrapping_mul(0x85ebca6b) >> 31
                } else {
                    seed
                };
                tape.finish = Finish::Bell {
                    low,
                    high,
                    actual: if draw.is_multiple_of(2) { low } else { high },
                };
                (
                    Path(tape),
                    if self == Bell {
                        "Get at least $6,180 today and $100 or more from the put at $159."
                    } else {
                        "Pick the best average and keep your tokens."
                    },
                    "Both final prices are equally likely in this game. Compare the averages, then rearrange the week.",
                    None,
                    "The final price set the payment. You can end ahead on the loan while your stock loses value.",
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
    // Draw the price of each layer of protection separately from the
    // bell. Keep premiums increasing and convex across the three strikes.
    let quotes = day.wrapping_mul(0x27d4eb2d).rotate_left(11);
    tape.loans[1].premium = Money::cents(2400 + (quotes % 7800) as i32);
    tape.loans[2].premium = Money::cents(21100 + ((quotes >> 13) % 16000) as i32);
    let higher_cash = quotes & (1 << 30) != 0;
    if let Goal::Hedge { cash, .. } = &mut tape.goal {
        *cash = Money::dollars(if higher_cash { 5990 } else { 5920 });
    }
    board.objective = "Choose the best average that meets today's goals.";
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

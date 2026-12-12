//! Last Bid. A buyer locks two bids, routes inventory, then faces a third
//! auction before the bridge clears. Each step returns the information that
//! has become public. Never treat a loan's put as part of the buyer's cash.
//!
//! The practice quotes are recorded. The three scored shifts, rivals,
//! commitments and inventory financing are fictional.
//!
//! ```
//! use floor_engine::last_bid::{Bid, Exit, Shift};
//! let fills = Shift::Double.lock([Bid::High, Bid::Low]).unwrap();
//! let position = fills.route(Exit::Hedged).unwrap();
//! assert_eq!(position.free().to_string(), "$542");
//! assert_eq!(position.finish(true).unwrap_err().to_string(), "$22");
//! assert_eq!(position.finish(false).unwrap().score().to_string(), "$30");
//! ```
pub mod practice;

use crate::{
    Loan, Money,
    auction::{self, Auction, Curve, Recovery, Settlement},
};

pub const CASH: Money = Money::dollars(1200);
pub const LOT: i32 = 5;
pub const CAP: i32 = 125;
pub const MARGIN: Money = Money::dollars(100);
pub const FEE: Money = Money::dollars(1);
pub const HEDGE_COST: Money = Money::dollars(5);
pub const SHIFTS: [Shift; 3] = [Shift::Double, Shift::Thin, Shift::Crossing];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    Double,
    Thin,
    Crossing,
}

/// The same two market endings apply to every exit and both players.
/// Local and bridge amounts are whole-lot proceeds net of execution costs.
struct Tape {
    settlement: i32,
    rivals: [i32; 2],
    local: [i32; 2],
    bridge: [i32; 2],
    short_close: [i32; 2],
    late_exit: i32,
}

impl Shift {
    pub fn number(self) -> usize {
        self as usize + 1
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Double => "Double default",
            Self::Thin => "Thin pools",
            Self::Crossing => "Last crossing",
        }
    }

    pub fn target(self) -> Money {
        Money::dollars(match self {
            Self::Double | Self::Thin => 35,
            Self::Crossing => 50,
        })
    }

    /// Public indications from the previous session. No exact bids or
    /// settlement values are published until the cash constraint passes.
    pub fn indications(self) -> [&'static str; 2] {
        match self {
            Self::Double => ["Busy   96-98%", "Quiet  91-94%"],
            Self::Thin | Self::Crossing => ["Quiet  91-94%", "Busy   96-98%"],
        }
    }

    pub fn outlook(self) -> &'static str {
        match self {
            Self::Double => "Another buyer may want five while the bridge is busy.",
            Self::Thin => "Local depth is thin. The last exit looks weak.",
            Self::Crossing => "Late demand is strong. Margin could tie up your cash.",
        }
    }

    fn tape(self) -> Tape {
        match self {
            Self::Double => Tape {
                settlement: 120,
                rivals: [96, 92],
                local: [594, 1130],
                bridge: [525, 640],
                short_close: [106, 129],
                late_exit: 579,
            },
            Self::Thin => Tape {
                settlement: 110,
                rivals: [92, 96],
                local: [545, 1032],
                bridge: [495, 615],
                short_close: [98, 122],
                late_exit: 551,
            },
            Self::Crossing => Tape {
                settlement: 120,
                rivals: [94, 96],
                local: [595, 1100],
                bridge: [590, 634],
                short_close: [116, 124],
                late_exit: 586,
            },
        }
    }

    /// These are hypothetical firm payments. A and B use settlement, with
    /// no substitution of the strike if settlement is unavailable. The
    /// rival wins ties. Lot C uses the engine's Dutch auction.
    pub fn lock(self, bids: [Bid; 2]) -> Result<Fills, Money> {
        let reserved = bids[0].reserve() + bids[1].reserve();
        if reserved > CASH {
            return Err(reserved - CASH);
        }
        let tape = self.tape();
        let loan = loan(CAP, 590);
        let put = loan.payout(tape.settlement);
        let lots = std::array::from_fn(|i| {
            let percent = bids[i].percent();
            let rival = tape.rivals[i];
            let price = payment(tape.settlement, percent.max(rival));
            Award {
                bid: bids[i],
                rival,
                ours: percent > rival,
                price,
                recovery: auction::waterfall(loan, price + put),
            }
        });
        Ok(Fills {
            shift: self,
            lots,
            loan,
            put,
        })
    }
}

/// Back out principal from the exact seven-day bill, as in the Surplus puzzle.
fn loan(strike: i32, due: i32) -> Loan {
    Loan {
        tokens: LOT,
        strike,
        principal: Loan::principal_for_due(Money::dollars(due)),
        premium: Money::ZERO,
    }
}

fn payment(reference: i32, percent: i32) -> Money {
    Money::dollars(LOT * reference).ceil(i64::from(percent), 100)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Bid {
    #[default]
    Pass,
    Low,
    High,
}

impl Bid {
    pub const ALL: [Self; 3] = [Self::Pass, Self::Low, Self::High];

    pub fn percent(self) -> i32 {
        match self {
            Self::Pass => 0,
            Self::Low => 95,
            Self::High => 97,
        }
    }

    pub fn reserve(self) -> Money {
        payment(CAP, self.percent())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Award {
    pub bid: Bid,
    pub rival: i32,
    pub ours: bool,
    pub price: Money,
    pub recovery: Recovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fills {
    shift: Shift,
    lots: [Award; 2],
    loan: Loan,
    put: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Local,
    Bridge,
    Hedged,
}

impl Exit {
    pub const ALL: [Self; 3] = [Self::Local, Self::Bridge, Self::Hedged];
}

impl Fills {
    pub fn lots(self) -> [Award; 2] {
        self.lots
    }

    pub fn settlement(self) -> i32 {
        self.shift.tape().settlement
    }

    pub fn loan(self) -> Loan {
        self.loan
    }

    pub fn put(self) -> Money {
        self.put
    }

    pub fn tokens(self) -> i32 {
        self.lots.iter().filter(|a| a.ours).count() as i32 * LOT
    }

    pub fn paid(self) -> Money {
        self.lots
            .iter()
            .filter(|a| a.ours)
            .fold(Money::ZERO, |sum, a| sum + a.price)
    }

    pub fn fees(self) -> Money {
        self.lots
            .iter()
            .filter(|a| a.bid != Bid::Pass)
            .fold(Money::ZERO, |sum, _| sum + FEE)
    }

    /// The bridge has a single slot. The buyer can sell any excess first,
    /// then post separate margin for a short on the acquired inventory.
    /// No inventory has exactly one continuation (Local, with zero sales).
    pub fn route(self, exit: Exit) -> Option<Position> {
        let tape = self.shift.tape();
        let local = self.tokens() - if exit == Exit::Local { 0 } else { LOT };
        let proceeds = match local {
            0 => Money::ZERO,
            LOT => Money::dollars(tape.local[0]),
            n if n == 2 * LOT => Money::dollars(tape.local[1]),
            _ => return None,
        };
        let margin = if exit == Exit::Hedged {
            MARGIN
        } else {
            Money::ZERO
        };
        let free = CASH - self.paid() + proceeds - margin;
        (free >= Money::ZERO).then_some(Position {
            fills: self,
            exit,
            proceeds,
            free,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    fills: Fills,
    exit: Exit,
    proceeds: Money,
    free: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    pub sale: Money,
    pub short_close: i32,
    /// Net of entry, close and carry costs. Zero for unhedged inventory.
    pub hedge: Money,
}

impl Delivery {
    pub fn net(self) -> Money {
        self.sale + self.hedge
    }
}

impl Position {
    pub fn fills(self) -> Fills {
        self.fills
    }

    pub fn exit(self) -> Exit {
        self.exit
    }

    pub fn local(self) -> Money {
        self.proceeds
    }

    pub fn free(self) -> Money {
        self.free
    }

    pub fn delivery(self) -> Option<[Delivery; 2]> {
        if self.exit == Exit::Local {
            return None;
        }
        let tape = self.fills.shift.tape();
        Some(std::array::from_fn(|i| {
            let short_close = tape.short_close[i];
            let hedge = if self.exit == Exit::Hedged {
                Money::dollars(LOT * (tape.settlement - short_close)) - HEDGE_COST
            } else {
                Money::ZERO
            };
            Delivery {
                sale: Money::dollars(tape.bridge[i]),
                short_close,
                hedge,
            }
        }))
    }

    pub fn late(self) -> LateLot {
        let market = Auction::open(
            loan(120, 570),
            25 * 3600,
            Settlement::Pending,
            Curve::Protocol,
        )
        .expect("the fallback deadline passed at hour 24");
        LateLot {
            loan: market.loan,
            ask: market.ask(72 * 60),
            resale: Money::dollars(self.fills.shift.tape().late_exit),
        }
    }

    /// Check capacity before any future payment, even on a profitable exit.
    /// The put never enters buyer profit. Margin is returned at delivery.
    pub fn finish(self, buy: bool) -> Result<Receipt, Money> {
        let late = self.late();
        if buy && self.free < late.ask {
            return Err(late.ask - self.free);
        }
        let put = late.loan.payout(114);
        let recovery = if buy {
            LateRecovery::Sold {
                at_sale: auction::waterfall(late.loan, late.ask),
                after: auction::waterfall(late.loan, late.ask + put),
            }
        } else {
            LateRecovery::Listed
        };
        let spread = if buy { late.spread() } else { Money::ZERO };
        let now = self.local() + spread - self.fills.paid() - self.fills.fees();
        let profit = self
            .delivery()
            .map_or([now; 2], |pair| pair.map(|d| now + d.net()));
        Ok(Receipt {
            position: self,
            put,
            recovery,
            profit,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateLot {
    pub loan: Loan,
    pub ask: Money,
    pub resale: Money,
}

impl LateLot {
    pub fn spread(self) -> Money {
        self.resale - self.ask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LateRecovery {
    /// No realized loss or distribution while unsold, even after settlement.
    Listed,
    Sold {
        at_sale: Recovery,
        after: Recovery,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt {
    pub position: Position,
    pub put: Money,
    pub recovery: LateRecovery,
    /// Selloff, then rally. Both are evaluated against the same decisions.
    pub profit: [Money; 2],
}

impl Receipt {
    pub fn score(self) -> Money {
        self.profit[0].min(self.profit[1])
    }

    pub fn cleared(self) -> bool {
        self.score() >= self.position.fills.shift.target()
    }
}

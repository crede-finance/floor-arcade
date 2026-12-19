//! Last Bid. A buyer locks two bids, routes inventory, then faces a third
//! lot before the bridge clears. Each step reveals only public information.
//! Never treat a loan's put as part of the buyer's cash.
//!
//! Practice uses recorded Elysium pool quotes and an unverified HyperCore
//! spot bid. The three scored shifts, rivals, commitments and inventory
//! financing are fictional.
//!
//! ```
//! use floor_engine::last_bid::{Bid, Exit, Shift};
//! let fills = Shift::Double.lock([Bid::High, Bid::Low]).unwrap();
//! let position = fills.route(Exit::Hedged).unwrap();
//! assert_eq!(position.free().to_string(), "$542");
//! assert_eq!(position.finish(true).unwrap_err().to_string(), "$22");
//! assert_eq!(position.finish(false).unwrap().score().to_string(), "$30");
//! ```
pub mod hypercore;
mod market;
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

/// A and B default at minute zero, when the one-hour bridge leaves.
pub const BRIDGE_MINUTES: u16 = hypercore::HOUR;
/// The desk gets one chance to buy C while proceeds and margin are locked.
pub const C_BID_MINUTE: u16 = 30;
/// C's Dutch auction was already running when A and B defaulted.
pub const C_HEAD_START_MINUTES: u16 = 42;
pub const C_AGE_AT_BID_MINUTES: u16 = C_HEAD_START_MINUTES + C_BID_MINUTE;

const _: () = assert!(0 < C_BID_MINUTE && C_BID_MINUTE < BRIDGE_MINUTES);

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

    /// A near miss earns a plus in the records, without clearing the shift.
    pub fn near_miss(self, score: Money) -> bool {
        score < self.target() && score >= self.target().ratio(4, 5)
    }

    pub fn indications(self, code: u16) -> [&'static str; 2] {
        if code != 0 {
            return market::generate(self, code).1;
        }
        match self {
            Self::Double => ["Busy   96-98%", "Quiet  91-94%"],
            _ => ["Quiet  91-94%", "Busy   96-98%"],
        }
    }

    pub fn outlook(self, code: u16) -> String {
        if code != 0 {
            return self.tape(code).forecast();
        }
        match self {
            Self::Double => "Another buyer may want five while the bridge is busy.",
            Self::Thin => "Local depth is thin. The last exit looks weak.",
            Self::Crossing => "Late demand is strong. A deposit could tie up your cash.",
        }
        .into()
    }

    fn tape(self, code: u16) -> Tape {
        if code != 0 {
            return market::generate(self, code).0;
        }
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
        self.lock_market(0, bids)
    }

    pub fn lock_market(self, code: u16, bids: [Bid; 2]) -> Result<Fills, Money> {
        if let Some(short) = bids[0].shortfall_with(bids[1]) {
            return Err(short);
        }
        let tape = self.tape(code);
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
            code,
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

fn shortfall(cost: Money, cash: Money) -> Option<Money> {
    (cost > cash).then_some(cost - cash)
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

    pub fn reserved_for(bids: [Self; 2]) -> Money {
        bids[0].reserve() + bids[1].reserve()
    }

    /// Only the two public reserves matter before the bids are locked.
    pub fn shortfall_with(self, other: Self) -> Option<Money> {
        shortfall(Self::reserved_for([self, other]), CASH)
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
    code: u16,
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
    pub fn market_code(self) -> u16 {
        self.code
    }

    pub fn lots(self) -> [Award; 2] {
        self.lots
    }

    pub fn settlement(self) -> i32 {
        self.shift.tape(self.code).settlement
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
        let tape = self.shift.tape(self.code);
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

    /// Two lots sold here share one pool. Show the five-token quote and
    /// the extra proceeds for the next five, never two independent quotes.
    pub fn local_split(self) -> Option<[Money; 2]> {
        if self.exit != Exit::Local || self.fills.tokens() != 2 * LOT {
            return None;
        }
        let first = Money::dollars(self.fills.shift.tape(self.fills.code).local[0]);
        Some([first, self.local() - first])
    }

    pub fn free(self) -> Money {
        self.free
    }

    pub fn delivery(self) -> Option<[Delivery; 2]> {
        if self.exit == Exit::Local {
            return None;
        }
        let tape = self.fills.shift.tape(self.fills.code);
        Some(tape.delivery(self.exit))
    }

    pub fn late(self) -> LateLot {
        self.fills.shift.tape(self.fills.code).late()
    }

    /// Check capacity before any future payment, even on a profitable exit.
    /// The put never enters buyer profit. Margin is returned at delivery.
    pub fn finish(self, buy: bool) -> Result<Receipt, Money> {
        let late = self.late();
        if buy && let Some(short) = late.shortfall(self.free) {
            return Err(short);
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
    pub fn shortfall(self, available: Money) -> Option<Money> {
        shortfall(self.ask, available)
    }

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Improvement {
    BuyC(Money),
    PassC(Money),
    Sale {
        exit: Exit,
        buy_c: bool,
        extra: Money,
    },
    Bids([Bid; 2]),
}

impl Receipt {
    pub fn score(self) -> Money {
        self.profit[0].min(self.profit[1])
    }

    pub fn cleared(self) -> bool {
        self.score() >= self.position.fills.shift.target()
    }

    /// Work backward through the dealer's decisions. Only suggest buying
    /// C if the chosen route actually left enough cash when C arrived.
    pub fn improvement(self, duel: bool) -> Option<Improvement> {
        if self.cleared() {
            return None;
        }
        let p = self.position;
        let spread = p.late().spread();
        if self.recovery == LateRecovery::Listed && p.buy_next() {
            return Some(Improvement::BuyC(spread));
        }
        if self.recovery != LateRecovery::Listed && spread < Money::ZERO {
            return Some(Improvement::PassC(Money::ZERO - spread));
        }
        let fills = p.fills();
        let (exit, best) = fills.best_sale(duel);
        if best > self.score() {
            return Some(Improvement::Sale {
                exit,
                buy_c: fills.route(exit).unwrap().buy_next(),
                extra: best - self.score(),
            });
        }
        Some(Improvement::Bids(
            fills.shift.suggest_bids(fills.code, duel),
        ))
    }
}

impl Tape {
    fn delivery(&self, exit: Exit) -> [Delivery; 2] {
        std::array::from_fn(|i| {
            let short_close = self.short_close[i];
            let hedge = if exit == Exit::Hedged {
                Money::dollars(LOT * (self.settlement - short_close)) - HEDGE_COST
            } else {
                Money::ZERO
            };
            Delivery {
                sale: Money::dollars(self.bridge[i]),
                short_close,
                hedge,
            }
        })
    }

    fn late(&self) -> LateLot {
        let market = Auction::open(
            loan(120, 570),
            25 * 3600,
            Settlement::Pending,
            Curve::Protocol,
        )
        .expect("the fallback deadline passed at hour 24");
        LateLot {
            loan: market.loan,
            ask: market.ask(i64::from(C_AGE_AT_BID_MINUTES) * 60),
            resale: Money::dollars(self.late_exit),
        }
    }
}

impl Shift {
    /// Public forecasts use the reference, never a numbered market's draw.
    pub fn reference(self, code: u16) -> i32 {
        if code == 0 {
            self.tape(code).settlement
        } else {
            120
        }
    }
    pub fn cost_at_reference(self, code: u16, bid: Bid) -> Money {
        payment(self.reference(code), bid.percent())
    }
    pub fn local_forecast(self, code: u16) -> [Money; 2] {
        let t = self.tape(code);
        let delta = (t.settlement - self.reference(code)) * LOT;
        [
            Money::dollars(t.local[0] - delta),
            Money::dollars(t.local[1] - 2 * delta),
        ]
    }
    pub fn routes(self, code: u16, duel: bool) -> &'static [Exit] {
        if self == Self::Double && code == 0 && !duel {
            &Exit::ALL[..2]
        } else {
            &Exit::ALL
        }
    }
    /// Return actions only. Never hand a pre-bid client the simulated fills.
    pub fn suggest_bids(self, code: u16, duel: bool) -> [Bid; 2] {
        Bid::ALL
            .into_iter()
            .flat_map(|a| Bid::ALL.map(|b| [a, b]))
            .filter_map(|bids| {
                let f = self.lock_market(code, bids).ok()?;
                Some((bids, f.best_sale(duel).1))
            })
            .max_by_key(|(_, score)| *score)
            .unwrap()
            .0
    }
}
impl Fills {
    pub fn cash_left(self) -> Money {
        CASH - self.paid()
    }
    pub fn best_sale(self, duel: bool) -> (Exit, Money) {
        self.shift
            .routes(self.code, duel)
            .iter()
            .filter_map(|&e| {
                let p = self.route(e)?;
                Some((e, p.finish(p.buy_next()).ok()?.score()))
            })
            .max_by_key(|(_, score)| *score)
            .unwrap()
    }
}
impl Position {
    pub fn buy_next(self) -> bool {
        self.late().shortfall(self.free()).is_none() && self.late().spread() > Money::ZERO
    }
    pub fn deposit(self) -> Money {
        if self.exit() == Exit::Hedged {
            MARGIN
        } else {
            Money::ZERO
        }
    }
    fn early_sales(self) -> [Money; 2] {
        self.local_split().unwrap_or_else(|| {
            [
                self.local(),
                self.delivery()
                    .map_or(Money::ZERO, |[a, b]| a.net().min(b.net())),
            ]
        })
    }

    pub fn worst_sale(self) -> Money {
        let [first, second] = self.early_sales();
        first + second
    }
}
impl Receipt {
    pub fn purchases(self) -> Money {
        self.position.fills().paid()
            + if self.recovery == LateRecovery::Listed {
                Money::ZERO
            } else {
                self.position.late().ask
            }
    }
    /// Two early five-token amounts and lot C in the lower ending.
    /// A zero indicates no sale. A price lock is included exactly once.
    pub fn sale_parts(self) -> [Money; 3] {
        let [first, second] = self.position.early_sales();
        let late = if self.recovery == LateRecovery::Listed {
            Money::ZERO
        } else {
            self.position.late().resale
        };
        [first, second, late]
    }
    pub fn sales(self) -> Money {
        self.sale_parts()
            .into_iter()
            .fold(Money::ZERO, |sum, sale| sum + sale)
    }
}

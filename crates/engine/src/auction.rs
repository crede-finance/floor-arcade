//! Whole-lot Dutch auctions for the default scenarios.
//!
//! [Auction::open] measures time from expiry. Once it opens, [Bid::arrival]
//! and [Sale::seconds] count from that opening, even if settlement comes late.
//! A settled put is held until sale. If the lot stays listed, the principal
//! remains outstanding and no realized loss can be reported.
//!
//! ```
//! use floor_engine::auction::{Auction, Bid, Curve, Settlement, example};
//!
//! let after_grace = 6 * 3600 + 1;
//! let auction = Auction::open(example(), after_grace, Settlement::Paid(60),
//!                             Curve::Illustration).unwrap();
//! let bid = Bid { arrival: 0, limit: 48 };
//! let sale = auction.clear(&[bid]).unwrap();
//! assert_eq!(sale.seconds, 25 * 60);
//! assert_eq!(auction.resolve(sale).principal_loss.to_string(), "$700");
//! ```
use crate::{Loan, Money, Sizing};

pub fn example() -> Loan {
    Loan::quote(
        100,
        90,
        Money::dollars(125),
        Sizing::Fixed(Money::dollars(8500)),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// A reported payoff becomes available only once the full amount arrives.
/// `Paid` carries the settlement price of the stock, in dollars per token.
pub enum Settlement {
    Paid(i32),
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Illustration,
    Protocol,
}

impl Curve {
    pub fn seconds(self) -> i64 {
        match self {
            Self::Illustration => 55 * 60,
            Self::Protocol => 6 * 3600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Auction {
    pub loan: Loan,
    pub reference: i32,
    pub curve: Curve,
    pub put: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// A standing limit in dollars per token. This represents a buyer willing
/// to wait, without assuming the protocol keeps an on-chain order book.
pub struct Bid {
    pub arrival: i64,
    pub limit: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sale {
    pub seconds: i64,
    pub bidder: usize,
    pub price: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovery {
    pub vault: Money,
    pub principal_loss: Money,
    pub missed_interest: Money,
    pub surplus: Money,
}

impl Auction {
    /// Time since expiry in seconds. A late report cannot reprice an open auction.
    pub fn open(loan: Loan, elapsed: i64, settlement: Settlement, curve: Curve) -> Option<Self> {
        if elapsed <= 6 * 3600 {
            return None;
        }
        let (reference, put) = match settlement {
            Settlement::Paid(price) => (price, loan.payout(price)),
            Settlement::Pending if elapsed > 24 * 3600 => (loan.strike, Money::ZERO),
            Settlement::Pending => return None,
        };
        Some(Self {
            loan,
            reference,
            curve,
            put,
        })
    }

    /// Interpolate the whole lot, rounding up only once. The minimum persists.
    pub fn ask(self, seconds: i64) -> Money {
        let duration = self.curve.seconds();
        let weight = 105 * duration - 55 * seconds.clamp(0, duration);
        Money::dollars(self.loan.tokens * self.reference).ceil(weight, 100 * duration)
    }

    /// Axis labels show a unit quote. All comparisons still use the full lot.
    pub fn unit_ask(self, seconds: i64) -> Money {
        self.ask(seconds).ratio(1, i64::from(self.loan.tokens))
    }

    /// Earliest possible fill for one standing limit, ignoring competing bids.
    pub fn preview_bid(self, limit: i32) -> Option<Sale> {
        self.clear(&[Bid { arrival: 0, limit }])
    }

    /// Each buyer waits for the first affordable second, even after another buyer arrives.
    /// Input order breaks ties between transactions in the same second.
    pub fn clear(self, bids: &[Bid]) -> Option<Sale> {
        bids.iter()
            .enumerate()
            .filter_map(|(bidder, bid)| {
                let limit = Money::dollars(bid.limit * self.loan.tokens);
                let mut end = self.curve.seconds().max(bid.arrival);
                if self.ask(end) > limit {
                    return None;
                }
                let mut start = bid.arrival.max(0);
                while start < end {
                    let mid = start + (end - start) / 2;
                    if self.ask(mid) > limit {
                        start = mid + 1;
                    } else {
                        end = mid;
                    }
                }
                Some(Sale {
                    bidder,
                    seconds: end,
                    price: self.ask(end),
                })
            })
            .min_by_key(|s| s.seconds)
    }

    /// Allocate the whole-lot trade and cash available at its resolution.
    /// A later payment can reduce the shortfall without changing the sale.
    pub fn resolve(self, sale: Sale) -> Recovery {
        waterfall(self.loan, sale.price + self.put)
    }
}

/// Recomputing cumulative allocation avoids counting the sale twice if a put settles late.
pub(crate) fn waterfall(loan: Loan, proceeds: Money) -> Recovery {
    let vault = proceeds.min(loan.due());
    Recovery {
        vault,
        principal_loss: (loan.principal - vault).max(Money::ZERO),
        missed_interest: loan.due() - vault.max(loan.principal),
        surplus: proceeds - vault,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lightpaper_and_waiting_buyers() {
        let a = Auction::open(example(), 21601, Settlement::Paid(60), Curve::Illustration).unwrap();
        let bid = |limit| Bid { arrival: 0, limit };
        assert_eq!(a.clear(&[bid(29)]), None);
        let sale = a
            .clear(&[
                bid(48),
                Bid {
                    arrival: 900,
                    limit: 40,
                },
            ])
            .unwrap();
        assert_eq!((sale.bidder, sale.seconds), (0, 1500));
        assert_eq!(
            (sale.price, a.put),
            (Money::dollars(4800), Money::dollars(3000))
        );
        let r = a.resolve(sale);
        assert_eq!(r.vault, Money::dollars(7800));
        assert_eq!(r.principal_loss, Money::dollars(700));
        assert_eq!(r.missed_interest.micros(), 16_301_370);
        assert_eq!(
            a.resolve(a.clear(&[bid(60)]).unwrap()).surplus.to_string(),
            "$483.70"
        );
        assert_eq!(
            a.clear(&[Bid {
                arrival: 4000,
                limit: 60
            }])
            .unwrap()
            .price,
            Money::dollars(3000)
        );
    }
    #[test]
    fn deadline_is_strict_and_late_allocation_is_cumulative() {
        let open = |t, s| Auction::open(example(), t, s, Curve::Protocol);
        assert!(open(21600, Settlement::Paid(60)).is_none());
        assert!(open(86400, Settlement::Pending).is_none());
        let a = open(86401, Settlement::Pending).unwrap();
        assert_eq!(a.reference, 90);
        assert_eq!(a.ask(21600), Money::dollars(4500));
        assert_eq!(open(86401, Settlement::Paid(60)).unwrap().reference, 60);
        let early = waterfall(example(), Money::dollars(6000));
        let late = waterfall(example(), Money::dollars(9000));
        assert_eq!(
            (late.vault - early.vault) + late.surplus,
            Money::dollars(3000)
        );
        assert_eq!(late.principal_loss, Money::ZERO);
    }
}

//! One fixed quote grid, two hypothetical purchases. Every size starts
//! at the same pool state. Selling 20 and then 5 against fresh pools would
//! spend the first 20 tokens' liquidity twice.

use crate::Money;

/// Reported HyperCore bid for 31.29 tokens. The raw snapshot is unavailable.
pub const SPOT_BID: Money = Money::cents(11_985);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    ViaHype,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub tokens: u8,
    pub benchmark: Money,
    pub cost: Money,
    pub direct: Money,
    pub via_hype: Money,
}

impl Quote {
    pub fn proceeds(self) -> Money {
        self.direct + self.via_hype
    }

    pub fn gross(self) -> Money {
        self.proceeds() - self.cost
    }
}

// Recorded at Elysium block 25,509,207 on 15 Dec 2026 at 22:52 UTC.
// See docs/last-bid.md for the calls. Only disjoint pool routes add.
fn quote(tokens: u8, direct: Money, via_hype: Money) -> Quote {
    let benchmark = SPOT_BID.ratio(i64::from(tokens), 1);
    Quote {
        tokens,
        benchmark,
        cost: benchmark.ratio(97, 100),
        direct,
        via_hype,
    }
}

/// The five-token offer considered in isolation.
pub fn five() -> Quote {
    quote(5, Money::ZERO, Money::from_micros(591_072_383))
}

impl Route {
    pub fn quote(self, extra: bool) -> Quote {
        let direct = Money::from_micros(587_601_944);
        let twenty = Money::from_micros(2_311_340_309);
        match (self, extra) {
            (Self::ViaHype, false) => quote(20, Money::ZERO, twenty),
            (Self::ViaHype, true) => quote(25, Money::ZERO, Money::from_micros(2_423_620_740)),
            (Self::Split, false) => quote(20, direct, Money::from_micros(1_752_366_247)),
            (Self::Split, true) => quote(25, direct, twenty),
        }
    }
}

impl Route {
    pub fn suggested() -> Self {
        [Self::ViaHype, Self::Split]
            .into_iter()
            .max_by_key(|r| r.quote(false).gross())
            .unwrap()
    }
    pub fn extra_sale(self) -> Money {
        self.quote(true).proceeds() - self.quote(false).proceeds()
    }
    pub fn buy_extra(self) -> bool {
        self.extra_sale() > five().cost
    }
}

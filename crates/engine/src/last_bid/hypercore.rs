//! Four independent five-token study cases compressed into a fictional rush.
//! Only the modeled payment and paired P&Ls come from the study (rounded to
//! cents). No order books, real auction sequence or live bridge assumptions.
use super::{Bid, Money};

pub const BANK: Money = Money::dollars(1500);
pub const DEPOSIT: Money = Money::dollars(640);
pub const TARGET: Money = Money::dollars(28);
pub const PREMIUM: Money = Money::dollars(3);
pub const HOUR: u16 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Local,
    Native,
    Instant,
    Stock,
}

impl Route {
    pub const ALL: [Self; 4] = [Self::Local, Self::Native, Self::Instant, Self::Stock];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    pub stocked: bool,
    pub premium: Option<Money>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    pub date: &'static str,
    pub minute: u16,
    anchor: Bid,
    payment: Money,
    immediate: Money,
    delayed: Money,
    pub local: Money,
    pub hurdle: Money,
}

// The active payments are mapped to a fictional 97% bid. The residual
// remains at 95%. Local quotes and rival minimum profits are game inputs.
pub const LOTS: [Lot; 4] = [
    Lot {
        date: "Dec 04",
        minute: 0,
        anchor: Bid::High,
        payment: Money::cents(71491),
        immediate: Money::cents(390),
        delayed: Money::cents(-99),
        local: Money::dollars(708),
        hurdle: Money::dollars(10),
    },
    Lot {
        date: "Dec 03",
        minute: 30,
        anchor: Bid::High,
        payment: Money::cents(75012),
        immediate: Money::cents(397),
        delayed: Money::cents(591),
        local: Money::dollars(752),
        hurdle: Money::dollars(10),
    },
    Lot {
        date: "Nov 12",
        minute: 60,
        anchor: Bid::Low,
        payment: Money::cents(83193),
        immediate: Money::cents(-3437),
        delayed: Money::cents(-3746),
        local: Money::dollars(789),
        hurdle: Money::dollars(10),
    },
    Lot {
        date: "Dec 01",
        minute: 80,
        anchor: Bid::High,
        payment: Money::cents(75620),
        immediate: Money::cents(328),
        delayed: Money::cents(469),
        local: Money::dollars(763),
        hurdle: Money::dollars(24),
    },
];

impl Lot {
    fn price(self, percent: i32) -> Money {
        self.payment
            .ratio(percent.into(), self.anchor.percent().into())
    }

    pub fn reference(self) -> Money {
        self.price(100)
    }
    pub fn cost(self, bid: Bid) -> Money {
        self.price(bid.percent())
    }

    // The study charges 0.5% of payment in addition to fixed and sale
    // costs. Retain that sensitivity when changing the modeled bid.
    fn net(self, price: Money, pnl: Money) -> Money {
        self.payment + pnl + (self.payment - price).ratio(5, 1000)
    }

    pub fn spot(self, bid: Bid) -> Money {
        self.net(self.cost(bid), self.immediate)
    }

    pub fn rival(self) -> i32 {
        (1..=100)
            .rev()
            .find(|&p| {
                let price = self.price(p);
                self.net(price, self.immediate) - price >= self.hurdle
            })
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub bid: Bid,
    pub route: Option<Route>,
    profit: Money,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Desk {
    terms: Terms,
    tickets: [Option<Ticket>; LOTS.len()],
    next: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Cash(Money),
    NoStock,
    Offline,
}

/// Only available after settlement. An alternative comes from a complete,
/// funded run under the same lease and bridge settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    Loss {
        lot: usize,
        amount: Money,
    },
    Opportunity {
        lot: usize,
        missed: bool,
        extra: Money,
        bid: Bid,
        route: Route,
    },
}

impl Desk {
    pub fn new(terms: Terms) -> Self {
        Self {
            terms,
            tickets: [None; LOTS.len()],
            next: 0,
        }
    }
    /// Cash-only standing buyer. Skip a lot if a prior sale is pending
    /// and there isn't enough remaining cash to honor the commitment.
    pub fn standing_profit() -> Money {
        let mut desk = Self::new(Terms {
            stocked: false,
            premium: None,
        });
        for _ in LOTS {
            let bid = if desk.check(Bid::Low, Route::Native).is_ok() {
                Bid::Low
            } else {
                Bid::Pass
            };
            desk.submit(bid, Route::Native).expect("funded or pass");
        }
        desk.cash() - BANK
    }

    pub fn terms(self) -> Terms {
        self.terms
    }
    pub fn lot(self) -> Option<Lot> {
        LOTS.get(self.next).copied()
    }
    pub fn history(&self) -> impl Iterator<Item = (Lot, Ticket)> + '_ {
        LOTS.into_iter().zip(self.tickets.iter().flatten().copied())
    }

    // Enumerate the remaining auctions through the real transition. Losing a
    // bid has the same effect as passing, and Pass needs no sale route.
    fn best_finish(self) -> Self {
        let Some(lot) = self.lot() else { return self };
        let rival = lot.rival();
        let mut pass = self;
        pass.submit(Bid::Pass, Route::Local).unwrap();
        let mut best = pass.best_finish();
        for bid in [Bid::Low, Bid::High] {
            if bid.percent() <= rival {
                continue;
            }
            for route in Route::ALL {
                let mut next = self;
                if next.submit(bid, route).is_ok() {
                    let end = next.best_finish();
                    if end.cash() > best.cash() {
                        best = end;
                    }
                }
            }
        }
        best
    }

    /// Return only the next move. Future rivals, transfers and prices stay hidden.
    pub fn suggested(&self) -> Option<(Bid, Route)> {
        self.lot()?;
        let ticket = self.best_finish().tickets[self.next]?;
        Some((ticket.bid, ticket.route.unwrap_or(Route::Local)))
    }

    pub fn closing_profit(&self) -> Option<Money> {
        self.lot().is_none().then(|| self.cash() - BANK)
    }

    pub fn miss(&self) -> Option<Miss> {
        if self.closing_profit()? >= TARGET {
            return None;
        }
        if let Some((i, t)) = self
            .tickets
            .iter()
            .flatten()
            .enumerate()
            .min_by_key(|(_, t)| t.profit)
            && t.profit < Money::ZERO
        {
            return Some(Miss::Loss {
                lot: i + 1,
                amount: Money::ZERO - t.profit,
            });
        }
        let best = Self::new(self.terms).best_finish();
        self.tickets
            .iter()
            .zip(best.tickets)
            .enumerate()
            .filter_map(|(i, (actual, alternative))| {
                let actual = actual.as_ref()?;
                let alternative = alternative?;
                let extra = alternative.profit - actual.profit;
                let route = alternative.route?;
                let missed = actual.route.is_none();
                (extra > Money::ZERO).then_some((
                    (missed, extra),
                    Miss::Opportunity {
                        lot: i + 1,
                        missed,
                        extra,
                        bid: alternative.bid,
                        route,
                    },
                ))
            })
            .max_by_key(|(key, _)| *key)
            .map(|(_, miss)| miss)
    }
    pub fn realized(&self, index: usize) -> Option<Money> {
        let ticket = self.tickets.get(index).copied().flatten()?;
        if ticket.route == Some(Route::Native)
            && self
                .lot()
                .is_some_and(|now| now.minute < LOTS[index].minute + HOUR)
        {
            return None;
        }
        Some(ticket.profit)
    }

    /// Isolated comparison for the receipt. Keep subsequent bids fixed.
    pub fn native_profit_at_close(&self, index: usize) -> Option<Money> {
        if self.lot().is_some() {
            return None;
        }
        let ticket = self.tickets.get(index).copied().flatten()?;
        ticket.route?;
        let lot = LOTS[index];
        let cost = lot.cost(ticket.bid);
        Some(lot.net(cost, lot.delayed) - cost)
    }

    pub fn pending(&self) -> impl Iterator<Item = (u16, Route)> + '_ {
        self.history().filter_map(|(lot, t)| {
            let due = lot.minute + HOUR;
            let route = t.route?;
            (matches!(route, Route::Native | Route::Stock) && due > self.lot()?.minute)
                .then_some((due, route))
        })
    }
    pub fn stocked(&self) -> bool {
        self.terms.stocked && !self.pending().any(|(_, r)| r == Route::Stock)
    }
    // Rebuild from settled entries. A stock sale pays now, but only its
    // replacement arrives later. Native sales pay once, on credit.
    pub fn cash(&self) -> Money {
        let mut cash = BANK;
        if self.terms.stocked && self.lot().is_some() {
            cash = cash - DEPOSIT;
        }
        for (i, (lot, t)) in self.history().enumerate() {
            cash = cash + self.realized(i).unwrap_or(Money::ZERO - lot.cost(t.bid));
        }
        cash
    }
    /// The full bid is due before any exit, including Instant, pays out.
    pub fn shortfall(&self, bid: Bid) -> Option<Money> {
        super::shortfall(self.lot()?.cost(bid), self.cash())
    }

    /// Route constraints apply independently of the cash needed to win a lot.
    /// A client can explain both even when the buyer can only pass.
    pub fn route_block(&self, route: Route) -> Option<Block> {
        match route {
            Route::Stock if !self.stocked() => Some(Block::NoStock),
            Route::Instant if self.terms.premium.is_none() => Some(Block::Offline),
            _ => None,
        }
    }

    pub fn check(&self, bid: Bid, route: Route) -> Result<(), Block> {
        if bid == Bid::Pass || self.lot().is_none() {
            return Ok(());
        }
        if let Some(shortfall) = self.shortfall(bid) {
            return Err(Block::Cash(shortfall));
        }
        self.route_block(route).map_or(Ok(()), Err)
    }
    pub fn cash_after_win(&self, bid: Bid, route: Route) -> Option<Money> {
        Some(self.cash() - self.lot()?.cost(bid) + self.sale_now(bid, route)?)
    }
    pub fn sale_now(&self, bid: Bid, route: Route) -> Option<Money> {
        self.check(bid, route).ok()?;
        let lot = self.lot()?;
        if bid == Bid::Pass {
            return None;
        }
        let proceeds = match route {
            Route::Native => Money::ZERO,
            Route::Instant => lot.spot(bid) - self.terms.premium?,
            Route::Stock => lot.spot(bid),
            Route::Local => lot.local,
        };
        Some(proceeds)
    }

    pub fn submit(&mut self, bid: Bid, route: Route) -> Result<(), Block> {
        let Some(lot) = self.lot() else { return Ok(()) };
        self.check(bid, route)?;
        let won = bid.percent() > lot.rival();
        let cost = lot.cost(bid);
        let profit = if won {
            if route == Route::Native {
                lot.net(cost, lot.delayed) - cost
            } else {
                self.cash_after_win(bid, route).expect("validated win") - self.cash()
            }
        } else {
            Money::ZERO
        };
        self.tickets[self.next] = Some(Ticket {
            bid,
            route: won.then_some(route),
            profit,
        });
        self.next += 1;
        Ok(())
    }
}

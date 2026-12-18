use crate::{Loan, Money, Sizing, usd};

pub const OPEN_PRICE: i32 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub change: i32,
    pub wick: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candle {
    pub card: Card,
    pub open: i32,
    pub low: i32,
    pub close: i32,
    pub line: Money,
}

impl Candle {
    /// Zero counts as a touch. Compare before rounding to display cents.
    pub fn clearance(&self) -> Money {
        Money::dollars(self.low) - self.line
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Practice,
    Bounce,
    Hold,
    Cover { minimum: Money },
    UnderwaterPremium,
    Hedge { cash: Money, protection: Money },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The sum of moves fixes the close. A bell adds one extra print after day
/// seven. Coverage is checked against the low case while cost uses `actual`.
pub enum Finish {
    Close,
    Bell { low: i32, high: i32, actual: i32 },
}

/// Public information at quote time. A forecast includes every price between
/// the bounds. A bell has two possible prints, with no indication of the draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outlook {
    Forecast { low: i32, high: i32 },
    Bell { low: i32, high: i32 },
}

#[derive(Debug, Clone)]
pub struct Tape {
    pub goal: Goal,
    pub cards: Vec<Card>,
    pub loans: Vec<Loan>,
    pub finish: Finish,
    pub max_swaps: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swap {
    pub a: usize,
    pub b: usize,
}

#[derive(Clone, Debug)]
/// The first touching low determines the margin sale index. Later candles
/// remain in the replay so a client can show what the borrower missed.
pub struct Replay {
    pub candles: Vec<Candle>,
    pub loan: Loan,
    pub price: i32,
    /// Equal-weight cost across the advertised bells, or actual cost for a fixed close.
    pub scoring_cost: Money,
    pub sale: Option<usize>,
    pub miss: Option<String>,
}

impl Replay {
    /// The sale that actually ended the loan takes priority over a deeper
    /// dip later. On a safe path, highlight the smallest gap to that day's
    /// accrued debt, which need not be the day with the lowest price.
    pub fn critical_day(&self) -> usize {
        self.sale.unwrap_or_else(|| {
            self.candles
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| c.clearance())
                .expect("a replay has at least one candle")
                .0
        })
    }

    pub fn gap(&self) -> Money {
        let n = self.candles[self.critical_day()].clearance();
        if n < Money::ZERO { Money::ZERO - n } else { n }
    }

    pub fn margin_interest(&self) -> Money {
        self.loan
            .interest(self.sale.map_or(self.candles.len(), |day| day + 1) as u8)
    }

    /// The price move after a sale is separate from interest charged by either lender.
    pub fn missed_move(&self) -> Option<Money> {
        self.sale.map(|i| {
            (Money::dollars(self.price) - self.candles[i].line)
                .ratio(i64::from(self.loan.tokens), 1)
        })
    }

    pub fn cost(&self) -> Money {
        self.loan.financing_cost(self.price)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
/// Derived ordering is intentional. Among solutions, minimize financing
/// cost first, then swaps. Equally efficient plans receive the same rank.
pub struct Efficiency {
    pub cost: Money,
    pub swaps: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Solution {
    pub offer: usize,
    pub first: Swap,
    pub second: Option<Swap>,
    pub efficiency: Efficiency,
}

impl Tape {
    /// Keep the path and the chosen ending out of clients' quote diagrams.
    pub fn outlook(&self) -> Option<Outlook> {
        match self.finish {
            Finish::Bell { low, high, .. } => Some(Outlook::Bell { low, high }),
            Finish::Close => match self.goal {
                Goal::Cover { .. } => Some(Outlook::Forecast {
                    low: 158,
                    high: 174,
                }),
                Goal::UnderwaterPremium => Some(Outlook::Forecast {
                    low: 165,
                    high: 175,
                }),
                Goal::Practice | Goal::Bounce | Goal::Hold | Goal::Hedge { .. } => None,
            },
        }
    }

    pub(crate) fn new(goal: Goal, moves: &[(i32, i32)]) -> Self {
        let sizing = match goal {
            Goal::Cover { .. } => Sizing::SameCash(Money::dollars(6250)),
            _ => Sizing::Fixed(Money::dollars(6300)),
        };
        let offers = [(153, 658), (162, 3454), (171, 11946)];
        let fixed = matches!(goal, Goal::Practice | Goal::Bounce | Goal::Hold);
        Self {
            goal,
            cards: moves
                .iter()
                .map(|&(change, wick)| Card { change, wick })
                .collect(),
            loans: offers
                .into_iter()
                .filter(|(k, _)| !fixed || *k == 162)
                .map(|(k, p)| Loan::quote(50, k, Money::cents(p), sizing))
                .collect(),
            finish: Finish::Close,
            max_swaps: if matches!(goal, Goal::Practice | Goal::Bounce | Goal::Hold) {
                1
            } else {
                2
            },
        }
    }

    /// Preview or replay an order without mutating its board. An empty slice
    /// previews the original tape. Illegal inputs return `None`. A legal miss
    /// still yields candles and a receipt to explain the failed objective.
    pub fn play(&self, offer: usize, swaps: &[Swap]) -> Option<Replay> {
        if swaps.len() > self.max_swaps {
            return None;
        }
        let loan = *self.loans.get(offer)?;
        let mut cards = self.cards.clone();
        for &Swap { a, b } in swaps {
            if a == b || a >= cards.len() || b >= cards.len() {
                return None;
            }
            cards.swap(a, b);
        }
        let candles: Vec<_> = cards
            .into_iter()
            .enumerate()
            .scan(OPEN_PRICE, |spot, (i, card)| {
                let open = *spot;
                *spot += card.change;
                Some(Candle {
                    card,
                    open,
                    close: *spot,
                    low: open.min(*spot) - card.wick,
                    line: loan.sale_line(i as u8 + 1),
                })
            })
            .collect();
        let price = match self.finish {
            Finish::Close => candles.last()?.close,
            Finish::Bell { actual, .. } => actual,
        };
        let sale = candles.iter().position(|c| c.clearance() <= Money::ZERO);
        let mut replay = Replay {
            candles,
            loan,
            price,
            scoring_cost: self
                .average(loan)
                .unwrap_or_else(|| loan.financing_cost(price)),
            sale,
            miss: None,
        };
        replay.miss = self.miss(&replay);
        Some(replay)
    }

    fn miss(&self, r: &Replay) -> Option<String> {
        let loan = r.loan;
        if !loan.eligible() {
            return Some("Repayment exceeds the buffered limit.".into());
        }
        if let Some(reason) = self.offer_miss(loan) {
            return Some(reason);
        }
        match (self.goal, r.sale) {
            (Goal::Bounce, None) => {
                let i = r.critical_day();
                let c = r.candles[i];
                return Some(format!(
                    "No sale. Day {} dipped to ${}, {} above the sale line. Make that day start lower.",
                    i + 1,
                    c.low,
                    usd(c.clearance())
                ));
            }
            (Goal::Bounce, Some(i)) if Money::dollars(r.candles[i].close) <= r.candles[i].line => {
                return Some(format!(
                    "Day {} sold, but the price did not recover that day. Pick a day that ends above the line.",
                    i + 1
                ));
            }
            (Goal::Bounce, Some(_)) | (_, None) => {}
            (_, Some(i)) => {
                let c = r.candles[i];
                let detail = format!(
                    "Day {} dipped to ${} and touched the {} sale line.",
                    i + 1,
                    c.low,
                    usd(c.line)
                );
                return Some(if self.loans.len() > 1 {
                    format!("Step 2. {detail} Try another swap.")
                } else {
                    format!("{detail} The ordinary loan sold your tokens.")
                });
            }
        }
        let paid = loan.payout(r.price);
        match self.goal {
            Goal::Practice | Goal::Bounce | Goal::Hold | Goal::Hedge { .. } => None,
            Goal::Cover { minimum } => (paid < minimum).then(|| {
                format!(
                    "Step 1. The put paid {}. You needed at least {}. Choose another put.",
                    usd(paid),
                    usd(minimum)
                )
            }),
            Goal::UnderwaterPremium => {
                if paid == Money::ZERO {
                    Some("Step 1. The put paid nothing. Choose a higher put strike.".into())
                } else if paid >= loan.premium {
                    Some("Step 1. The put paid at least as much as it cost. This goal needs a smaller payment.".into())
                } else {
                    None
                }
            }
        }
    }

    /// Only show constraints that distinguish at least two public offers.
    pub fn limits(&self) -> (Option<Money>, Option<Money>) {
        let (Goal::Hedge { cash, protection }, Some(Outlook::Bell { low, .. })) =
            (self.goal, self.outlook())
        else {
            return (None, None);
        };
        let matters =
            |f: &dyn Fn(&Loan) -> bool| self.loans.iter().any(f) && !self.loans.iter().all(f);
        (
            matters(&|l| l.cash() < cash).then_some(cash),
            matters(&|l| l.payout(low) < protection).then_some(protection),
        )
    }
    pub fn average(&self, l: Loan) -> Option<Money> {
        let Outlook::Bell { low, high } = self.outlook()? else {
            return None;
        };
        Some((l.financing_cost(low) + l.financing_cost(high)).ratio(1, 2))
    }
    pub fn offer_miss(&self, l: Loan) -> Option<String> {
        let (Goal::Hedge { cash, protection }, Some(Outlook::Bell { low, .. })) =
            (self.goal, self.outlook())
        else {
            return None;
        };
        if l.cash() < cash {
            Some(format!(
                "You need {} today. {} missing. Pick a cheaper put.",
                usd(cash),
                usd(cash - l.cash())
            ))
        } else if l.payout(low) < protection {
            Some(format!(
                "At ${low} the ${} put pays {}. Need {}. Pick a higher put.",
                l.strike,
                usd(l.payout(low)),
                usd(protection)
            ))
        } else {
            None
        }
    }

    pub(crate) fn pairs(&self) -> impl Iterator<Item = Swap> {
        (0..self.cards.len()).flat_map(|a| (a + 1..self.cards.len()).map(move |b| Swap { a, b }))
    }

    /// The solver submits the same orders as a player.
    pub fn solutions(&self) -> impl Iterator<Item = Solution> {
        (0..self.loans.len()).flat_map(move |offer| self.plans(offer, self.max_swaps))
    }

    pub(crate) fn plans(&self, offer: usize, limit: usize) -> impl Iterator<Item = Solution> {
        self.pairs().flat_map(move |first| {
            let extras = self.pairs().take_while(move |_| limit == 2).map(Some);
            std::iter::once(None)
                .chain(extras)
                .filter_map(move |second| {
                    let plan = [first, second.unwrap_or(first)];
                    let swaps = if second.is_some() { 2 } else { 1 };
                    let r = self.play(offer, &plan[..swaps])?;
                    r.miss.is_none().then_some(Solution {
                        offer,
                        first,
                        second,
                        efficiency: Efficiency {
                            cost: r.scoring_cost,
                            swaps,
                        },
                    })
                })
        })
    }

    pub fn best(&self) -> Option<Efficiency> {
        self.solutions().map(|s| s.efficiency).min()
    }
}

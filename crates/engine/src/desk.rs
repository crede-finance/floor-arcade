use crate::{
    Loan, Money, Sizing,
    auction::{self, Auction, Bid, Curve, Recovery, Settlement},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desk {
    Storm,
    BuyBack,
    Surplus,
    Credit,
    Headroom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Limit(i32),
    Repay,
    Walk,
    Fund { loan: Loan, available: i32 },
    Borrow { loan: Loan, screen: Money },
}

/// Whole-lot trade before any late settlement. A client can chart the
/// components of recovery without parsing text or replaying a bid.
#[derive(Debug, Clone, Copy)]
pub struct Clearing {
    pub market: Auction,
    pub sale: auction::Sale,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub outcome: DeskOutcome,
    pub notes: Vec<String>,
    pub miss: Option<String>,
    pub efficient: bool,
}

/// Facts from the submitted decision. In particular, a late settlement is a
/// separate scenario and must never increase the cash available at the sale.
#[derive(Debug, Clone, Copy)]
pub enum DeskOutcome {
    Repaid {
        loan: Loan,
        put: Money,
    },
    Listed {
        market: Auction,
        limit: i32,
    },
    Sold(Clearing),
    Rebuy {
        clearing: Clearing,
        purchase: Option<Money>,
    },
    Unfunded {
        loan: Loan,
        available: i32,
    },
    Funded {
        clearing: Clearing,
        late_put: Money,
        late: Recovery,
    },
    Borrowed {
        loan: Loan,
        finish: i32,
        target: Money,
    },
}

impl Clearing {
    /// Per-token price paid by the winning bidder, derived from the entire lot.
    pub fn unit_price(self) -> Money {
        self.sale.price.ratio(1, i64::from(self.market.loan.tokens))
    }
    /// A compact text alternative to a chart. The sale and the paid put are
    /// separate inputs, even when the vault ultimately receives the whole bill.
    pub fn cash_lines(self) -> [String; 3] {
        let Self { market, sale } = self;
        let r = market.resolve(sale);
        let tokens = market.loan.tokens;
        [
            format!(
                "Minute {} / {}   {tokens} x {} = {} sale + {} put",
                sale.seconds / 60,
                market.curve.seconds() / 60,
                self.unit_price(),
                sale.price,
                market.put
            ),
            format!(
                "Vault {} of {}   Surplus {}",
                r.vault,
                market.loan.due(),
                r.surplus
            ),
            format!(
                "Principal lost {}   Missed interest {}",
                r.principal_loss, r.missed_interest
            ),
        ]
    }
}

impl Report {
    /// Return the terms of this specific request, even if it failed the
    /// funding check. The desk's example loan can have a different principal.
    pub fn loan(&self) -> Loan {
        use DeskOutcome::*;
        match self.outcome {
            Repaid { loan, .. } | Unfunded { loan, .. } | Borrowed { loan, .. } => loan,
            Listed { market, .. } => market.loan,
            Sold(c) | Rebuy { clearing: c, .. } | Funded { clearing: c, .. } => c.market.loan,
        }
    }

    /// Only a completed auction has a price and a recovery waterfall.
    pub fn clearing(&self) -> Option<Clearing> {
        use DeskOutcome::*;
        match self.outcome {
            Sold(c) | Rebuy { clearing: c, .. } | Funded { clearing: c, .. } => Some(c),
            Repaid { .. } | Listed { .. } | Unfunded { .. } | Borrowed { .. } => None,
        }
    }

    /// Include the sale breakdown once, regardless of how a client draws it.
    pub fn lines(&self) -> Vec<String> {
        self.clearing()
            .into_iter()
            .flat_map(Clearing::cash_lines)
            .chain(self.notes.iter().cloned())
            .collect()
    }
}

impl Desk {
    pub fn choices(self) -> Vec<Choice> {
        use Choice::*;
        match self {
            Self::Storm => vec![Limit(28), Limit(40), Limit(48), Limit(55), Limit(60)],
            Self::Surplus => vec![Limit(45), Limit(51), Limit(54), Limit(57), Limit(63)],
            Self::BuyBack => vec![Repay, Walk, Limit(44), Limit(48), Limit(56)],
            Self::Credit => [(8000, 40), (8500, 100), (4400, 100)]
                .into_iter()
                .map(|(principal, available)| Fund {
                    loan: Loan {
                        principal: Money::dollars(principal),
                        ..self.loan()
                    },
                    available,
                })
                .collect(),
            Self::Headroom => [(85, 60, 65), (90, 110, 125), (95, 240, 675)]
                .into_iter()
                .map(|(k, screen, full)| Borrow {
                    loan: Loan::quote(100, k, Money::dollars(full), Sizing::Maximum),
                    screen: Money::dollars(screen),
                })
                .collect(),
        }
    }

    pub fn loan(self) -> Loan {
        match self {
            // Back out principal from the exact amount the vault is owed.
            Self::Surplus => Loan {
                principal: Loan::principal_for_due(Money::dollars(8400)),
                ..auction::example()
            },
            Self::BuyBack | Self::Storm | Self::Credit | Self::Headroom => auction::example(),
        }
    }

    pub fn play(self, index: usize) -> Option<Report> {
        let choice = *self.choices().get(index)?;
        let loan = self.loan();
        Some(match choice {
            Choice::Fund { loan, available } => credit(loan, available),
            Choice::Borrow { loan, .. } => headroom(loan),
            Choice::Repay => Report {
                outcome: DeskOutcome::Repaid {
                    loan,
                    put: loan.payout(60),
                },
                notes: vec![
                    format!("Repay {} in grace. Keep 100 tokens.", loan.due()),
                    format!(
                        "Claim {} put. Net outlay {}.",
                        loan.payout(60),
                        loan.due() - loan.payout(60)
                    ),
                ],
                miss: Some("Safe return, but over budget.".into()),
                efficient: false,
            },
            Choice::Walk => self.auction(None),
            Choice::Limit(limit) => self.auction(Some(limit)),
        })
    }

    /// Bidding desks share a settled stock reference, one second after grace.
    /// No auction has opened yet while selecting a new loan on the other desks.
    pub fn bid_market(self) -> Option<Auction> {
        match self {
            Self::Storm | Self::Surplus | Self::BuyBack => Auction::open(
                self.loan(),
                21601,
                Settlement::Paid(60),
                Curve::Illustration,
            ),
            Self::Credit | Self::Headroom => None,
        }
    }

    /// The standing rival is public before the player commits to a bid.
    pub fn rival_limit(self) -> Option<i32> {
        match self {
            Self::BuyBack => Some(47),
            Self::Storm | Self::Surplus => Some(29),
            Self::Credit | Self::Headroom => None,
        }
    }

    fn auction(self, limit: Option<i32>) -> Report {
        let market = self
            .bid_market()
            .expect("only bidding desks can submit a limit");
        let loan = market.loan;
        let competitor = self.rival_limit().expect("a bidding desk has a rival");
        let bids = [
            Bid {
                arrival: 0,
                limit: competitor,
            },
            Bid {
                arrival: 0,
                limit: limit.unwrap_or(0),
            },
        ];
        let Some(sale) = market.clear(&bids) else {
            return Report {
                outcome: DeskOutcome::Listed {
                    market,
                    limit: limit.unwrap_or(0),
                },
                notes: vec![
                    "Still listed at $30. Vault received $0.".into(),
                    format!(
                        "Market holds the {} put until the entire lot sells.",
                        market.put
                    ),
                    format!(
                        "{} principal outstanding. No loss booked yet.",
                        loan.principal
                    ),
                ],
                miss: Some("No buyer reached the minimum ask.".into()),
                efficient: false,
            };
        };
        let r = market.resolve(sale);
        let mut lines = Vec::new();
        let miss = match self {
            Self::Storm => (r.principal_loss != Money::dollars(700))
                .then(|| "Only unrecovered principal counts toward $700.".into()),
            Self::Surplus if r.vault < loan.due() => Some(format!(
                "Vault still owed {} including interest.",
                loan.due() - r.vault
            )),
            Self::Surplus => {
                (r.surplus > Money::ZERO).then(|| "The borrower still has surplus.".into())
            }
            Self::BuyBack => {
                let repay = loan.due() - market.put;
                let net = sale.price - r.surplus;
                if sale.bidder == 1 {
                    lines.push(format!("You won. Net outlay {net} vs {repay} to repay."));
                    lines.push(format!(
                        "Saved {}. Another buyer could have beaten you.",
                        repay - net
                    ));
                    (net > Money::dollars(5000))
                        .then(|| "You got the tokens but spent too much.".into())
                } else {
                    lines.push("Your rival won. You have no tokens.".into());
                    Some("Walking away puts the whole lot at risk.".into())
                }
            }
            Self::Credit | Self::Headroom => unreachable!("only auction desks take limits"),
        };
        let clearing = Clearing { market, sale };
        Report {
            outcome: if self == Desk::BuyBack {
                DeskOutcome::Rebuy {
                    clearing,
                    purchase: (sale.bidder == 1).then_some(sale.price - r.surplus),
                }
            } else {
                DeskOutcome::Sold(clearing)
            },
            notes: lines,
            efficient: miss.is_none(),
            miss,
        }
    }
}

fn credit(loan: Loan, available: i32) -> Report {
    if available < loan.tokens {
        return Report {
            outcome: DeskOutcome::Unfunded { loan, available },
            notes: vec![format!(
                "Only {available} of 100 puts available. No loan funded."
            )],
            miss: Some("A screen quote cannot cover a partial fill.".into()),
            efficient: false,
        };
    }
    let market =
        Auction::open(loan, 86401, Settlement::Pending, Curve::Protocol).expect("past deadline");
    let sale = market
        .clear(&[Bid {
            arrival: 0,
            limit: 45,
        }])
        .expect("bid at minimum");
    let Recovery { vault, surplus, .. } = market.resolve(sale);
    let late_put = loan.payout(60);
    let late = auction::waterfall(loan, sale.price + late_put);
    let miss = (vault < loan.due()).then(|| "The pending put was unavailable at sale.".into());
    Report {
        outcome: DeskOutcome::Funded {
            clearing: Clearing { market, sale },
            late_put,
            late,
        },
        notes: vec![
            format!(
                "Past +24h   Put unpaid. Reference ${} strike.",
                market.reference
            ),
            "The lot sold 6h later. If $3000 arrives at +36h ...".into(),
            format!(
                "Extra to vault {}   Extra to borrower {}",
                late.vault - vault,
                late.surplus - surplus
            ),
            format!("Remaining principal loss {}", late.principal_loss),
        ],
        efficient: miss.is_none(),
        miss,
    }
}

fn headroom(loan: Loan) -> Report {
    let finish = 88;
    let target = Money::dollars(8250);
    let cost = loan.financing_cost(finish);
    let best = Desk::Headroom
        .choices()
        .into_iter()
        .filter_map(|choice| match choice {
            Choice::Borrow { loan, .. } if loan.cash() >= target => {
                Some(loan.financing_cost(finish))
            }
            _ => None,
        })
        .min();
    Report {
        outcome: DeskOutcome::Borrowed {
            loan,
            finish,
            target,
        },
        notes: vec![
            format!(
                "Strike ${}    5% buffer    Cap {}",
                loan.strike,
                loan.ceiling()
            ),
            format!(
                "Repay    {} + {} interest = {}",
                loan.principal,
                loan.interest(7),
                loan.due()
            ),
            format!(
                "Cash     {} - {} premium = {}",
                loan.principal,
                loan.premium,
                loan.cash()
            ),
            format!("At ${finish}   Put payout {}", loan.payout(finish)),
            format!("Financing cost {cost}"),
            "The screen price could not fill all 100 puts.".into(),
        ],
        miss: (loan.cash() < target)
            .then(|| format!("Short of today's target by {}.", target - loan.cash())),
        efficient: Some(cost) == best,
    }
}

use std::{
    fmt,
    ops::{Add, Sub},
};

/// Synthetic USDC. Display rounding must never enter a comparison or a waterfall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Self = Self(0);
    pub const fn dollars(n: i32) -> Self {
        Self(n as i64 * 1_000_000)
    }
    pub const fn cents(n: i32) -> Self {
        Self(n as i64 * 10_000)
    }
    pub const fn from_micros(n: i64) -> Self {
        Self(n)
    }
    pub const fn micros(self) -> i64 {
        self.0
    }
    pub(crate) fn ratio(self, num: i64, den: i64) -> Self {
        Self(self.0 * num / den)
    }
    pub(crate) fn ceil(self, num: i64, den: i64) -> Self {
        debug_assert!(self.0 >= 0 && num >= 0 && den > 0);
        Self((self.0 * num + den - 1) / den)
    }
}

impl Add for Money {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Money {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cents = (self.0.unsigned_abs() + 5000) / 10000;
        if self.0 < 0 && cents > 0 {
            write!(f, "-")?;
        }
        write!(f, "${}", cents / 100)?;
        if !cents.is_multiple_of(100) {
            write!(f, ".{:02}", cents % 100)?;
        }
        Ok(())
    }
}

/// Group thousands for game text after rounding to display cents.
pub fn usd(value: Money) -> String {
    let mut text = value.to_string();
    let end = text.find('.').unwrap_or(text.len());
    let first = if text.starts_with('-') { 2 } else { 1 };
    for i in (first + 1..end).rev().skip(2).step_by(3) {
        text.insert(i, ',');
    }
    text
}

pub const DAYS: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Which quantity stays fixed as the strike changes.
/// Same-cash comparisons can change the matching margin loan's sale line.
pub enum Sizing {
    Fixed(Money),
    SameCash(Money),
    Maximum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Terms at funding. The strike is dollars per token and the premium covers
/// the entire lot. The funded term in these puzzles always lasts seven days.
pub struct Loan {
    pub tokens: i32,
    pub strike: i32,
    pub principal: Money,
    pub premium: Money,
}

/// Public terms that prevent a loan from being funded, independent of
/// price forecasts, puzzle goals and settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FundingBlock {
    MissingPuts(i32),
    NegativePremium,
    NoCash,
    RepaymentCap(Money),
}

impl Loan {
    /// Largest principal whose bill, including rounded interest, fits the limit.
    pub(crate) fn principal_for_due(limit: Money) -> Money {
        limit.ratio(3650, 3650 + i64::from(DAYS))
    }

    pub(crate) fn quote(tokens: i32, strike: i32, premium: Money, sizing: Sizing) -> Self {
        let cap = Self::cap(tokens, strike);
        let principal = match sizing {
            Sizing::Fixed(amount) => amount,
            Sizing::SameCash(target) => target + premium,
            Sizing::Maximum => Self::principal_for_due(cap),
        };
        Self {
            tokens,
            strike,
            principal,
            premium,
        }
    }

    fn cap(tokens: i32, strike: i32) -> Money {
        Money::dollars(tokens * strike).ratio(95, 100)
    }
    /// Repayment limit after the example market's 5% buffer, including interest.
    pub fn ceiling(self) -> Money {
        Self::cap(self.tokens, self.strike)
    }
    pub fn cash(self) -> Money {
        self.principal - self.premium
    }
    /// Ten percent simple APR on a 365-day year. Round once after multiplying
    /// by elapsed days. Adding individually rounded daily charges changes the bill.
    pub fn interest(self, days: u8) -> Money {
        self.principal.ceil(i64::from(days), 3650)
    }
    pub fn due(self) -> Money {
        self.principal + self.interest(DAYS)
    }
    pub fn funding_block(self, available: i32) -> Option<FundingBlock> {
        if available < self.tokens {
            Some(FundingBlock::MissingPuts(self.tokens - available))
        } else if self.premium < Money::ZERO {
            Some(FundingBlock::NegativePremium)
        } else if self.cash() <= Money::ZERO {
            Some(FundingBlock::NoCash)
        } else if self.due() > self.ceiling() {
            Some(FundingBlock::RepaymentCap(self.ceiling()))
        } else {
            None
        }
    }
    pub fn eligible(self) -> bool {
        self.funding_block(self.tokens).is_none()
    }
    pub fn token_change(self, price: i32) -> Money {
        Money::dollars((price - crate::OPEN_PRICE) * self.tokens)
    }
    pub fn unit_payout(self, price: i32) -> i32 {
        (self.strike - price).max(0)
    }
    pub fn payout(self, price: i32) -> Money {
        Money::dollars((self.strike - price).max(0) * self.tokens)
    }
    /// Assume full repayment and a settled put. A negative result measures
    /// financing alone. It excludes any change in the value of the tokens.
    pub fn financing_cost(self, price: i32) -> Money {
        self.due() - self.cash() - self.payout(price)
    }
    /// Only the margin comparator can sell on a low. It borrows the same principal.
    pub fn sale_line(self, day: u8) -> Money {
        (self.principal + self.interest(day)).ceil(5, 4 * i64::from(self.tokens))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn funding_failures_use_the_actual_lot_and_unrounded_terms() {
        let loan = Loan::quote(100, 90, Money::dollars(65), Sizing::Maximum);
        assert_eq!(loan.funding_block(40), Some(FundingBlock::MissingPuts(60)));
        assert_eq!(loan.funding_block(100), None);
        for (invalid, reason) in [
            (
                Loan {
                    premium: Money(-1),
                    ..loan
                },
                FundingBlock::NegativePremium,
            ),
            (
                Loan {
                    premium: loan.principal,
                    ..loan
                },
                FundingBlock::NoCash,
            ),
            (
                Loan {
                    principal: loan.principal + Money(1),
                    ..loan
                },
                FundingBlock::RepaymentCap(loan.ceiling()),
            ),
        ] {
            assert!(!invalid.eligible());
            assert_eq!(invalid.funding_block(invalid.tokens), Some(reason));
        }
    }

    #[test]
    fn ceiling_includes_rounded_interest() {
        for k in [85, 90, 95] {
            let loan = Loan::quote(100, k, Money::dollars(65), Sizing::Maximum);
            assert!(loan.eligible());
            assert!(
                !Loan {
                    principal: loan.principal + Money(1),
                    ..loan
                }
                .eligible()
            );
        }
    }
    #[test]
    fn repayments_do_not_use_display_cents() {
        let loan = Loan::quote(
            50,
            162,
            Money::cents(3454),
            Sizing::Fixed(Money::dollars(6300)),
        );
        assert_eq!(loan.interest(7).micros(), 12_082_192);
        assert_eq!(loan.sale_line(4).to_string(), "$157.67");
        assert_eq!(loan.financing_cost(160).to_string(), "-$53.38");
    }
}

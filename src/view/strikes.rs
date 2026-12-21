use super::*;
use floor_engine::{DAYS, Goal, Loan, Money, OPEN_PRICE, Outlook, Tape};

pub(super) fn net(cost: Money) -> String {
    if cost < Money::ZERO {
        format!("{} ahead", usd(Money::ZERO - cost))
    } else {
        format!("pay {}", usd(cost))
    }
}
pub(super) fn outcome(cost: Money) -> String {
    if cost < Money::ZERO {
        format!("end {}", net(cost))
    } else {
        net(cost)
    }
}
pub(super) fn payout(loan: Loan, price: i32) -> String {
    let payment = loan.payout(price);
    if payment == Money::ZERO {
        "none".into()
    } else {
        usd(payment)
    }
}

fn borrowed(loan: Loan) -> String {
    format!(
        "You borrow {} against {} tokens worth ${OPEN_PRICE} each.",
        usd(loan.principal),
        loan.tokens
    )
}

impl Sheet {
    pub(super) fn ending_bill(&mut self, t: &Tape, index: usize, low: i32, high: i32) {
        let l = t.loans[index];
        let n = l.tokens;
        self.rule("BOTH ENDINGS   /   EQUALLY LIKELY");
        let w = ((self.width - 18) / 3).min(20);
        self.line(
            Net,
            format!(
                "  PUT STRIKE  COST{:>w$}{:>w$}{:>w$}",
                format!("AT ${low}"),
                format!("AT ${high}"),
                "AVERAGE"
            ),
        );
        for (i, &loan) in t.loans.iter().enumerate() {
            if !loan.eligible() {
                continue;
            }
            let mark = if i == index { "▸" } else { " " };
            self.ink_choice(
                if i == index { Selected } else { Body },
                format!(
                    "{mark}{}  ${:<4}{:>9}{:>w$}{:>w$}{:>w$}",
                    i + 1,
                    loan.strike,
                    usd(loan.premium),
                    net(loan.financing_cost(low)),
                    net(loan.financing_cost(high)),
                    net(t.average(loan).unwrap())
                ),
            );
        }
        self.gap();
        self.para(Heading, &borrowed(l));
        self.para(
            Body,
            &format!(
                "{} - {} put cost = {} cash today.",
                usd(l.principal),
                usd(l.premium),
                usd(l.cash())
            ),
        );
        for price in [low, high] {
            let paid = l.payout(price);
            self.para(
                Heading,
                &if paid > Money::ZERO {
                    format!(
                        "At ${price} the put pays (${} - ${price}) x {n} = {}.",
                        l.strike,
                        usd(paid)
                    )
                } else {
                    format!(
                        "At ${price} the put pays $0. The price is at or above ${}.",
                        l.strike
                    )
                },
            );
            let interest = usd(l.interest(DAYS));
            let cost = usd(l.premium);
            let total = l.financing_cost(price);
            self.para(
                Body,
                &if total < Money::ZERO {
                    format!(
                        "{} - {cost} put cost - {interest} interest = {}.",
                        usd(paid),
                        net(total)
                    )
                } else {
                    format!(
                        "{cost} put cost + {interest} interest - {} paid. You {}.",
                        usd(paid),
                        net(total)
                    )
                },
            );
        }
        self.gap();
        self.para(
            Net,
            &format!(
                "{} borrowed + {} interest = {} due.",
                usd(l.principal),
                usd(l.interest(DAYS)),
                usd(l.due())
            ),
        );
        self.para(
            Net,
            &format!(
                "The put protects {}. Repayment cap at 95% of that value is {}.",
                usd(l.payout(0)),
                usd(l.ceiling())
            ),
        );
        self.para(
            Net,
            &format!(
                "Day one sale line {}. Touch it and the ordinary loan sells.",
                usd(l.sale_line(1))
            ),
        );
        self.controls = "Enter return    ? guide".into();
    }

    pub(super) fn offers(&mut self, t: &Tape, index: usize) {
        let l = t.loans[index];
        let n = l.tokens;
        self.rule("STEP 1 OF 3   CHOOSE YOUR PROTECTION");
        let (cash, pay) = t.limits();
        match t.outlook().unwrap() {
            Outlook::Bell { low, high } => {
                self.para(Body, &borrowed(l));
                self.para(
                    Body,
                    "A put pays if the final price is below the put strike.",
                );
                self.para(
                    Net,
                    &format!("Both final prices, ${low} and ${high}, are equally likely."),
                );
                let mut goal = vec![];
                if let Some(c) = cash {
                    goal.push(format!("{} today", usd(c)))
                }
                if let Some(p) = pay {
                    goal.push(format!("{} from the put at the lower price", usd(p)))
                }
                let compare = t
                    .loans
                    .iter()
                    .filter(|&&l| t.offer_miss(l).is_none())
                    .count()
                    > 1;
                if goal.is_empty() {
                    self.goal("Pick the offer with the best average.");
                } else {
                    let target = goal.join(" and at least ");
                    let suffix = if compare {
                        " Pick the best qualifying average."
                    } else {
                        ""
                    };
                    self.goal(&format!("Get at least {target}.{suffix}"));
                }
                self.gap();
                // Only compare averages that can meet the public goals. The
                // bill still shows each price, put cost and individual sum.
                let w = ((self.width - 13) / 3).min(20);
                let mut header = "  PUT STRIKE ".to_string();
                if cash.is_some() {
                    header.push_str(&format!("{:>w$}", "CASH TODAY"));
                }
                if pay.is_some() {
                    header.push_str(&format!("{:>w$}", "PUT PAYS"));
                }
                header.push_str(&format!("{:>w$}", "AVERAGE"));
                self.line(Net, header);
                for (i, &loan) in t.loans.iter().enumerate() {
                    if !loan.eligible() {
                        self.ink_choice(
                            Net,
                            format!("×{}  ${}   Above repayment limit", i + 1, loan.strike),
                        );
                        continue;
                    }
                    let mark = if i == index { "▸" } else { " " };
                    let mut row = format!("{mark}{}  ${:<8}", i + 1, loan.strike);
                    for (value, limit) in [(loan.cash(), cash), (loan.payout(low), pay)] {
                        if let Some(min) = limit {
                            let status = if value < min {
                                format!("{} ×", usd(value))
                            } else {
                                "OK".into()
                            };
                            row.push_str(&format!("{status:>w$}"));
                        }
                    }
                    let average = if t.offer_miss(loan).is_some() {
                        "-".into()
                    } else {
                        net(t.average(loan).unwrap())
                    };
                    row.push_str(&format!("{average:>w$}"));
                    self.ink_choice(if i == index { Selected } else { Body }, row);
                }
                self.gap();
                if cash.is_none() && pay.is_none() {
                    self.para(
                        Heading,
                        &format!(
                            "This put costs {} today. At the lower price it pays {}.",
                            usd(l.premium),
                            usd(l.payout(low))
                        ),
                    );
                } else if t.offer_miss(l).is_some() {
                    self.para(
                        Alert,
                        if cash.is_some_and(|min| l.cash() < min) {
                            "This leaves too little cash today. Pick a cheaper put."
                        } else {
                            "This pays too little if the price falls. Pick a higher put."
                        },
                    );
                }
                self.para(Body, "The average counts interest, put cost and what the put pays. V shows the sums for both endings.");
                self.line(Net, "At the lower price, your stock loses value.");
                self.line(
                    Net,
                    format!(
                        "(${OPEN_PRICE} - ${low}) x {n} = {} less than today.",
                        usd(Money::ZERO - l.token_change(low))
                    ),
                );
            }
            Outlook::Forecast { low, high } => {
                self.para(
                    Body,
                    &format!(
                        "A put protects {n} tokens. It pays for each dollar below the put strike."
                    ),
                );
                if let Goal::Cover { minimum } = t.goal {
                    self.goal(&format!(
                        "Get at least {} from the put and keep your tokens.",
                        usd(minimum)
                    ));
                    self.para(
                        Heading,
                        &format!(
                            "You receive {} with every offer. A dearer put means a bigger loan.",
                            usd(l.cash())
                        ),
                    );
                } else {
                    self.goal("Get a payment smaller than the put cost. Keep your tokens.")
                }
                self.gap();
                let same_cash = matches!(t.goal, Goal::Cover { .. });
                let cash_title = if same_cash { "" } else { "   CASH TODAY" };
                self.line(
                    Net,
                    format!("    PUT STRIKE   PUT COST{cash_title}   AT ${low}   AT ${high}"),
                );
                for (i, &offer) in t.loans.iter().enumerate() {
                    let today = if same_cash {
                        String::new()
                    } else {
                        format!("{:>13}", usd(offer.cash()))
                    };
                    self.ink_choice(
                        if index == i { Selected } else { Body },
                        format!(
                            "{}{}  ${:<10}{:>9}{today}{:>10}{:>10}",
                            if index == i { "▸" } else { " " },
                            i + 1,
                            offer.strike,
                            usd(offer.premium),
                            payout(offer, low),
                            payout(offer, high)
                        ),
                    );
                }
                self.gap();
                self.para(
                    Net,
                    "The last two columns show what the put pays at each end of the forecast.",
                );
                if l.payout(low) > Money::ZERO {
                    self.para(
                        Heading,
                        &format!(
                            "At ${low}, the put pays ${} per token x {n} = {}.",
                            l.unit_payout(low),
                            usd(l.payout(low))
                        ),
                    );
                }
            }
        }
    }
}

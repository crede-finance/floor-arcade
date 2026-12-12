//! The quote screen gets only loan terms and the public outlook. Neither the
//! order of cards nor the selected closing print can affect a single pixel.
use super::{Ink::*, Sheet, plot::Diagram, usd};
use floor_engine::{DAYS, Goal, Loan, Money, OPEN_PRICE, Outlook};

impl Sheet {
    pub(super) fn wide_offers(
        &mut self,
        offers: &[Loan],
        goal: Goal,
        outlook: Outlook,
        selected: usize,
        objective: &str,
    ) {
        let loan = offers[selected];
        let same_cash = matches!(goal, Goal::Cover { .. });
        match goal {
            Goal::Cover { minimum } => self.goal(&format!(
                "Save the margin loan. Take {} today and collect at least {minimum} from the put.",
                usd(loan.cash())
            )),
            Goal::Hedge { cash, protection } if protection > Money::ZERO => self.goal(&format!(
                "Save the margin loan. Get {}+ today and a {protection}+ put payout at the low bell.",
                usd(cash)
            )),
            _ => self.goal(objective),
        }
        self.line(Body, match outlook {
            Outlook::Bell { .. } => "Keep every low above the margin sale line. The final price stays hidden until the replay.",
            Outlook::Forecast { .. } if same_cash => "A higher premium means borrowing more for the same cash. That raises the margin sale line.",
            Outlook::Forecast { .. } => "Find insurance that pays yet still costs money. The forecast covers a range of possible closing prices.",
        });
        self.gap();
        let rule = self.remaining() >= 18;
        let height = (self.remaining() - 2 - usize::from(rule)).min(25);
        self.columns(47, height, |terms, risk| {
            terms.quote_terms(offers, selected, same_cash);
            risk.put_scenarios(offers, selected, outlook);
        });
        if rule {
            self.separator();
        }
        self.split(
            (
                Heading,
                format!("Each $1 below strike pays ${0} on {0} tokens.", loan.tokens),
            ),
            (
                Net,
                "Financing cost = interest + premium − put payout.".into(),
            ),
        );
        self.split(
            (
                Body,
                "Lock to see the week. Reopening offers counts as a retry.".into(),
            ),
            (Dim, "Token gains and losses are separate.".into()),
        );
        self.controls = "1–3 or ↑↓ select   [ENTER] lock strike   [H] hint   [V] bill".into();
    }

    fn quote_terms(&mut self, offers: &[Loan], selected: usize, same_cash: bool) {
        self.split(
            (Selected, " PICK A STRIKE ".into()),
            (Net, "STEP 1 / 2".into()),
        );
        self.space_at(15);

        // Only compare values that change between quotes. When cash is fixed,
        // buying more cover also raises the competing margin loan's sale line.
        let last = self.width - if same_cash { 37 } else { 31 };
        let row = |key: &str, strike: &str, premium: &str, amount: &str, line: &str| {
            if same_cash {
                format!("{key}{strike:>8}{premium:>10}{amount:>12}{line:>last$}  ")
            } else {
                format!("{key}{strike:>10}{premium:>14}{amount:>last$}  ")
            }
        };
        let column = if same_cash { "PRINCIPAL" } else { "CASH TODAY" };
        self.line(Net, row("  KEY", "STRIKE", "PREMIUM", column, "D1 LINE"));
        for (i, q) in offers.iter().enumerate() {
            if i > 0 {
                self.space_at(21);
            }
            let mark = if i == selected { '>' } else { ' ' };
            let amount = if same_cash { q.principal } else { q.cash() };
            self.choice(
                i == selected,
                row(
                    &format!("{mark} [{}]", i + 1),
                    &format!("${}", q.strike),
                    &usd(q.premium),
                    &usd(amount),
                    &usd(q.sale_line(1)),
                ),
            );
        }
        self.space_at(16);
        self.separator();
        let q = offers[selected];
        self.split(
            (Heading, format!("${} STRIKE", q.strike)),
            (Net, format!("{DAYS} DAYS  /  10% APR")),
        );
        self.space_at(19);
        self.split((Body, "Principal".into()), (Body, usd(q.principal)));
        self.split((Body, "Interest".into()), (Body, usd(q.interest(DAYS))));
        self.space_at(22);
        self.split((Heading, "Due at expiry".into()), (Bright, usd(q.due())));
        self.split((Heading, "Cash today".into()), (Bright, usd(q.cash())));
        self.space_at(17);
        self.split(
            (Body, format!("{} tokens × ${}", q.tokens, q.strike)),
            (Body, usd(Money::dollars(q.tokens * q.strike))),
        );
        self.split(
            (Body, "Repayment cap after 5% buffer".into()),
            (Body, usd(q.ceiling())),
        );
        self.space_at(18);
        self.split(
            (Net, "Margin sale line   /   Day 1".into()),
            (Heading, usd(q.sale_line(1))),
        );
    }

    fn put_scenarios(&mut self, offers: &[Loan], selected: usize, outlook: Outlook) {
        let q = offers[selected];
        self.split(
            (Selected, " PUT PAYOUT ".into()),
            (
                Net,
                format!("{} TOKENS   /   ${OPEN_PRICE} START", q.tokens),
            ),
        );
        self.space_at(15);
        let height = self.height - self.rows.len() - 4;
        let peak = offers
            .iter()
            .map(|loan| loan.payout(MIN_PRICE))
            .max()
            .expect("a selected quote");
        self.rows
            .extend(payoff(self.width, height, q, peak, outlook).rows());
        self.separator();
        match outlook {
            Outlook::Bell { low, high } => {
                let w = self.width - 35;
                let row =
                    |label: &str, put: &str, cost: &str| format!("{label:<18}{put:>16}{cost:>w$} ");
                self.line(Net, row("POSSIBLE BELL", "PUT PAYOUT", "FINANCING COST"));
                for price in [low, high] {
                    self.line(
                        Heading,
                        row(
                            &format!("◆   ${price}"),
                            &usd(q.payout(price)),
                            &usd(q.financing_cost(price)),
                        ),
                    );
                }
            }
            Outlook::Forecast { low, high } => {
                // Payout decreases with the expiry price. The financing bill
                // increases by the same amount, so its endpoints are reversed.
                let range = |a, b| {
                    if a == b {
                        usd(a)
                    } else {
                        format!("{} to {}", usd(a), usd(b))
                    }
                };
                self.split(
                    (Heading, "Put payout across forecast".into()),
                    (Bright, range(q.payout(high), q.payout(low))),
                );
                self.split(
                    (Body, "Interest + premium".into()),
                    (Body, usd(q.interest(DAYS) + q.premium)),
                );
                self.split(
                    (Body, "Financing cost across forecast".into()),
                    (Body, range(q.financing_cost(low), q.financing_cost(high))),
                );
            }
        }
    }
}

// Fix both axes across all three strikes. Moving the cursor must never make
// the same dollar of protection look larger by rescaling the graph.
const MIN_PRICE: i32 = 150;
fn payoff(width: usize, height: usize, loan: Loan, peak: Money, outlook: Outlook) -> Diagram {
    let mut chart = Diagram::new(width, height);
    let left = 8;
    let right = width - 3;
    let zero = height - 3;
    let span = right - left;
    let domain = (OPEN_PRICE - MIN_PRICE) as usize;
    let x = |price: i32| left + ((price - MIN_PRICE) as usize * span + domain / 2) / domain;
    let strike = x(loan.strike);
    let top = peak.micros();
    let band = |price: i32| {
        let amount = loan.payout(price).micros();
        // A small positive payout still needs its own row above zero.
        ((amount * 2 * zero as i64 + top / 2) / top).max(i64::from(amount > 0)) as usize
    };
    let y = |price| zero - band(price).div_ceil(2);
    let (low, high) = match outlook {
        Outlook::Bell { low, high } | Outlook::Forecast { low, high } => (low, high),
    };
    for row in 0..zero {
        chart.dot(left - 1, row, Dim, '│');
        chart.dot(strike, row, Net, '┊');
    }
    chart.label(0, 0, Dim, &format!("{:>6}", usd(peak)));
    chart.label(
        0,
        y(MIN_PRICE),
        Body,
        &format!("{:>6}", usd(loan.payout(MIN_PRICE))),
    );
    chart.label(0, zero, Body, "    $0 └");
    chart.label(left, zero, Dim, &"─".repeat(span + 1));
    if low < loan.strike {
        chart.label(0, y(low), Heading, &format!("{:>6}", usd(loan.payout(low))));
        chart.label(left, y(low), Dim, &"┄".repeat(x(low) - left));
    }
    // Interpolate between the engine's exact endpoints of this straight line.
    let slope = strike - left;
    for col in left..strike {
        let h = (((strike - col) * band(MIN_PRICE) + slope / 2) / slope).max(1);
        chart.dot(
            col,
            zero - h.div_ceil(2),
            Up,
            if h % 2 == 1 { '▄' } else { '▀' },
        );
    }
    chart.label(strike, zero, Net, &"━".repeat(right - strike + 1));
    chart.dot(strike, zero, Heading, '┴');
    chart.label((strike + right) / 2 - 4, zero - 2, Dim, "NO PAYOUT");
    let title = format!("${} STRIKE", loan.strike);
    if right - strike >= title.len() + 2 {
        chart.label(strike, 0, Heading, &format!("▼ {title}"));
    } else {
        chart.label(strike - title.len() - 1, 0, Heading, &format!("{title} ▼"));
    }
    chart.label(left - 1, zero + 1, Dim, &format!("${MIN_PRICE}"));
    chart.label(right - 1, zero + 1, Dim, &format!("${OPEN_PRICE}"));
    match outlook {
        Outlook::Bell { .. } => {
            for price in [low, high] {
                chart.dot(x(price), y(price), Selected, '◆');
                chart.label(x(price) - 1, zero + 1, Bright, &format!("${price}"));
            }
            chart.label((left + right) / 2 - 8, zero + 2, Dim, "Price at expiry →");
        }
        Outlook::Forecast { .. } => {
            let len = x(high) - x(low) - 1;
            chart.label(x(low), zero + 1, Net, &format!("└{}┘", "─".repeat(len)));
            let caption = format!("${low}–${high} FORECAST");
            chart.label(
                (x(low) + x(high)) / 2 - caption.chars().count() / 2,
                zero + 2,
                Heading,
                &caption,
            );
        }
    }
    chart
}

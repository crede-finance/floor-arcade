use super::*;
use floor_engine::{DAYS, Goal, Replay, Tape};
use strikes::net;

impl Sheet {
    pub(super) fn verdict(&mut self, a: &App, reason: Option<&str>, title: &str) {
        let stars = a.round.score();
        let grade = match stars {
            None => "TRY AGAIN".to_string(),
            Some(0) => "SOLVED".into(),
            Some(s) => format!(
                "{} {}  {s}/3",
                a.lights.banner,
                "*".repeat(s.min(a.lights.lit) as usize)
            ),
        };
        self.split(
            (Heading, title.into()),
            (if reason.is_some() { Alert } else { Win }, grade),
        );
        if let Some(reason) = reason {
            self.para(Alert, reason)
        }
        self.controls = if stars.is_some() {
            "Enter continue   R replay   V bill   C card"
        } else {
            "R retry   V bill   M menu"
        }
        .into();
    }
    pub(super) fn comparison(&mut self, a: &App, t: &Tape, r: &Replay) {
        let l = r.loan;
        let title = if t.loans.len() > 1 {
            "STEP 3 OF 3   WHAT HAPPENED"
        } else {
            "WHAT HAPPENED"
        };
        let running = a.reveal.is_some();
        if running {
            self.rule(title);
            self.line(Net, "Watch for a touch of the sale line.");
            self.controls = "Enter skip replay".into()
        } else {
            self.verdict(a, r.miss.as_deref(), title);
            if r.miss.is_none() {
                self.para(
                    Win,
                    if t.goal == Goal::Bounce {
                        "Solved. The ordinary loan sold before the recovery."
                    } else if t.loans.len() == 1 {
                        "Solved. Both loans kept your tokens."
                    } else if a.round.score() == Some(1) {
                        "Solved. Try a better offer or fewer swaps for more stars."
                    } else {
                        "Solved. Both loans kept your tokens. You chose the best offer."
                    },
                );
            }
        }
        let show = |s: &mut Sheet| {
            if running {
                return;
            }
            let i = r.critical_day();
            s.para(
                Body,
                &if r.sale.is_some() {
                    format!(
                        "Ordinary loan sold on day {} at {}.",
                        i + 1,
                        usd(r.candles[i].line)
                    )
                } else {
                    format!(
                        "Ordinary loan survived. Day {} was {} above the line.",
                        i + 1,
                        usd(r.gap())
                    )
                },
            );
            if t.goal == Goal::Bounce {
                if r.sale.is_some() {
                    s.para(
                        Net,
                        &format!("Stock rose to ${}. The borrower missed that gain.", r.price),
                    );
                }
                return;
            }
            if t.loans.len() == 1 || s.height >= 26 {
                s.para(Net, "Floor cannot sell early, in any order of days.");
            }
            if a.round.board.level == floor_engine::Level::Practice {
                return;
            }
            s.gap();
            s.rule(&format!("YOUR FLOOR LOAN   /   FINAL PRICE ${}", r.price));
            let paid = l.payout(r.price);
            s.line(
                Body,
                format!(
                    "Interest {}   +   put cost {}",
                    usd(l.interest(DAYS)),
                    usd(l.premium)
                ),
            );
            s.para(
                Body,
                &format!(
                    "Put paid {}. Price ended {} ${}.",
                    usd(paid),
                    if r.price < l.strike {
                        "below"
                    } else if r.price == l.strike {
                        "at"
                    } else {
                        "above"
                    },
                    l.strike
                ),
            );
            s.line(Bright, format!("You {}", strikes::outcome(r.cost())));
            if let Some((low, high)) = charts::bounds(t.finish) {
                let alt = if r.price == low { high } else { low };
                let best = matches!(&a.round.phase,floor_engine::Phase::Result(floor_engine::Receipt::Path{best,..}) if best.cost==r.scoring_cost && t.offer_miss(l).is_none());
                s.para(
                    Heading,
                    &format!(
                        "At ${alt} you would {}. Average {}{}.",
                        strikes::outcome(l.financing_cost(alt)),
                        net(r.scoring_cost),
                        if best { ", the best" } else { "" }
                    ),
                );
            }
        };
        let chart = |s: &mut Sheet, h| s.week(r, t, None, Some(a.reveal.unwrap_or(usize::MAX)), h);
        if self.width >= WIDE {
            self.gap();
            self.columns(57, self.remaining(), |left, right| {
                chart(left, (left.height - 6).clamp(5, 15));
                show(right)
            });
        } else {
            let mut bill = Sheet {
                width: self.width,
                height: self.height,
                ..Default::default()
            };
            show(&mut bill);
            let h = self
                .remaining()
                .saturating_sub(bill.rows.len() + 4)
                .clamp(5, 12);
            chart(self, h);
            self.rows.extend(bill.rows)
        }
    }
}

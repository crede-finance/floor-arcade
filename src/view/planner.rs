//! The wide day inspector follows one card through a proposed or staged swap.
//! Keep the week on the left fixed until the second pick. The close-up only
//! needs public candles and the first sale, never the grade or closing print.
use super::{
    App, Ink,
    Ink::*,
    Sheet, aligned,
    charts::{View, bounds, clearance, sale_range},
    plot::day_chart,
    usd,
};
use floor_engine::{Candle, Finish, Goal, Level, Money, Plan, Replay, Swap, Tape};

#[derive(Clone, Copy)]
enum Change {
    Preview,
    Staged,
}

#[derive(Clone, Copy)]
struct Comparison {
    change: Change,
    from: usize,
    before: Candle,
}

struct Day {
    index: usize,
    candle: Candle,
    sale: Option<usize>,
    comparison: Option<Comparison>,
}

impl Day {
    fn inspect(tape: &Tape, plan: &Plan, week: &Replay, index: usize) -> Self {
        let current = Self {
            index,
            candle: week.candles[index],
            sale: week.sale,
            comparison: None,
        };
        // Reorder the entire tape. Moving a card changes the opens in
        // between, so a different day might now trigger the first sale.
        if let Some(from) = plan.first {
            if from == index {
                return current;
            }
            let mut swaps = plan.swaps.clone();
            swaps.push(Swap { a: from, b: index });
            let preview = tape.play(plan.offer, &swaps).expect("a legal next swap");
            return Self {
                index,
                candle: preview.candles[index],
                sale: preview.sale,
                comparison: Some(Comparison {
                    change: Change::Preview,
                    from,
                    before: week.candles[from],
                }),
            };
        }

        // Compare to the immediately preceding draft, including a first
        // swap if the player just staged their second. Either end can be inspected.
        if let Some((&Swap { a, b }, earlier)) = plan.swaps.split_last()
            && (index == a || index == b)
        {
            let from = if index == b { a } else { b };
            let previous = tape
                .play(plan.offer, earlier)
                .expect("a legal previous draft");
            return Self {
                comparison: Some(Comparison {
                    change: Change::Staged,
                    from,
                    before: previous.candles[from],
                }),
                ..current
            };
        }
        current
    }

    fn preview(&self) -> Option<Comparison> {
        self.comparison
            .filter(|c| matches!(c.change, Change::Preview))
    }

    fn status(&self, goal: Goal) -> (Ink, String) {
        let gap = self.candle.clearance();
        match self.sale {
            Some(i) if i == self.index => {
                let action = if self.preview().is_some() {
                    "WOULD SELL"
                } else {
                    "MARGIN SALE"
                };
                (Alert, action.into())
            }
            Some(i) if i < self.index => (Heading, format!("SALE ON D{}", i + 1)),
            None if goal == Goal::Bounce && gap > Money::ZERO && gap <= Money::dollars(1) => {
                (Heading, "NEAR MISS".into())
            }
            _ => (Heading, "NO SALE HERE".into()),
        }
    }

    fn lesson(&self, goal: Goal, picked: bool) -> String {
        match self.sale {
            Some(i) if i < self.index => format!(
                "Margin sold on day {}. Later lows cannot sell the same tokens again.",
                i + 1
            ),
            _ if picked => {
                "The move and its wick travel together. Inspect another day to preview it.".into()
            }
            Some(i) if i == self.index && Money::dollars(self.candle.close) > self.candle.line => {
                "Margin sells before the bounce. The close comes too late to help.".into()
            }
            Some(i) if i == self.index => {
                "The low triggers a margin sale. Floor keeps the tokens until expiry.".into()
            }
            _ if goal == Goal::Bounce => {
                "A rising day can still trigger a sale if its wick reaches the line.".into()
            }
            _ => "The line rises with interest. Floor can ride out the dip.".into(),
        }
    }
}

impl Sheet {
    pub(super) fn wide_plan(&mut self, app: &App, tape: &Tape, plan: &Plan) {
        let week = tape.play(plan.offer, &plan.swaps).expect("valid draft");
        let focus = app.focused_day(&week);
        let day = Day::inspect(tape, plan, &week, focus);
        let level = app.round.board.level;
        let loan = week.loan;
        let objective = match tape.goal {
            Goal::Bounce => "Force a margin sale, then close above the line that same day.".into(),
            Goal::Cover { minimum } => format!(
                "Avoid a sale. Take {} today. Get at least {minimum} from the put.",
                usd(loan.cash())
            ),
            Goal::Hedge { cash, protection } if protection > Money::ZERO => format!(
                "Avoid a sale. Take {}+ today. Get {protection}+ from the put at the lower bell.",
                usd(cash)
            ),
            _ => app.round.board.objective.to_owned(),
        };
        self.plan_line(
            "GOAL",
            objective,
            (
                Net,
                format!("SWAPS  {} / {}", plan.swaps.len(), tape.max_swaps),
            ),
        );
        match level {
            Level::Practice => self.line(
                Body,
                "Add the move to the open. A wick dips lower first. Margin sells at 80% loan-to-value. Floor holds.",
            ),
            Level::Bounce => self.line(
                Body,
                format!(
                    "The first low on or below the sale line sells all {} tokens. The wick moves with its card.",
                    loan.tokens
                ),
            ),
            _ => {
                let context = match bounds(tape.finish) {
                    Some((low, high)) => format!("BELL   ${low} or ${high}   /   Both must stay safe"),
                    None if level == Level::Gap => "Each $1 below strike pays $50 at expiry.".into(),
                    None if level == Level::Double => "Two wicks   /   Each travels with its card".into(),
                    None => "STRIKE LOCKED    /    STEP 2 OF 2".into(),
                };
                let terms = format!(
                    "Strike ${}   Premium {}   Cash today {}",
                    loan.strike, usd(loan.premium), usd(loan.cash())
                );
                self.split((Net, terms), (Body, context));
            }
        }
        self.gap();
        // Leave the action and current margin status visible even at 120 × 24.
        let height = (self.remaining() - 3).min(34);
        self.columns(69, height, |left, right| {
            let view = View::Week {
                focus,
                picked: plan.first,
                from: day.comparison.map(|c| c.from),
            };
            left.path(&week, view, Finish::Close, height);
            right.close_up(&day, tape.goal, plan.first.is_some(), week.critical_day());
        });
        self.separator();
        self.plan_controls(plan, tape, &week, &day);
    }

    fn plan_line(&mut self, label: &str, message: String, tail: (Ink, String)) {
        let mut row = vec![(Selected, format!(" {label} "))];
        row.extend(aligned(
            self.width - label.len() - 2,
            (Heading, format!(" {message}")),
            tail,
        ));
        self.rows.push(row);
    }

    fn close_up(&mut self, day: &Day, goal: Goal, picked: bool, critical: usize) {
        let index = day.index;
        let current = index + 1;
        let label = match day.preview() {
            Some(pair) => format!(" DAY {} → {current} ", pair.from + 1),
            None => format!(" DAY {current} "),
        };
        let kind = match day.comparison.map(|c| c.change) {
            Some(Change::Preview) => "IF SWAPPED",
            Some(Change::Staged) => "SWAP STAGED",
            None if picked => "PICKED",
            None if day.sale == Some(index) => "FIRST SALE",
            None if index == critical => "CLOSEST LOW",
            None => "INSPECT",
        };
        self.split((Selected, label), (Heading, kind.into()));
        self.space_at(17);
        // One status line, then five rows for the calculation or comparison.
        let rule = self.height >= 15;
        let height = self.height - self.rows.len() - 6 - usize::from(rule);
        let c = day.candle;
        self.rows
            .extend(day_chart(c, day.sale == Some(index), self.width, height));
        self.split(
            day.status(goal),
            (Bright, format!("{} the line", clearance(c.clearance()))),
        );
        if rule {
            self.separator();
        }
        if let Some(pair) = day.comparison {
            self.compare_card(pair, index, c);
        } else {
            let change = c.card.change;
            let sign = if change < 0 { '−' } else { '+' };
            let wick = c.card.wick;
            self.split(
                (Net, "MOVE".into()),
                (
                    Body,
                    format!("${} {sign} ${} = ${}", c.open, change.abs(), c.close),
                ),
            );
            let dip = if wick > 0 {
                format!("${} − ${wick} = ${}", c.open.min(c.close), c.low)
            } else {
                "No extra dip".to_owned()
            };
            self.split((Net, "WICK".into()), (Body, dip));
            self.space();
            self.para(Body, &day.lesson(goal, picked));
        }
    }

    fn compare_card(&mut self, pair: Comparison, index: usize, now: Candle) {
        let before = pair.before;
        let (old, new) = match pair.change {
            Change::Preview => ("NOW", "IF"),
            Change::Staged => ("WAS", "NOW"),
        };
        let signed = |c: Candle| {
            let gap = c.clearance();
            match gap.cmp(&Money::ZERO) {
                std::cmp::Ordering::Less => format!("−{}", Money::ZERO - gap),
                std::cmp::Ordering::Equal => gap.to_string(),
                std::cmp::Ordering::Greater => format!("+{gap}"),
            }
        };
        let right = (self.width - 10) / 2;
        let mut row = |label: &str, a: String, b: String, ink| {
            let mut line = aligned(self.width - right, (ink, label.into()), (ink, a));
            let emphasis = if ink == Body { Heading } else { ink };
            line.push((emphasis, format!("{b:>right$}")));
            self.rows.push(line);
        };
        row(
            "SAME CARD",
            format!("{old} D{}", pair.from + 1),
            format!("{new} D{}", index + 1),
            Net,
        );
        row(
            "Open",
            format!("${}", before.open),
            format!("${}", now.open),
            Body,
        );
        row(
            "Low",
            format!("${}", before.low),
            format!("${}", now.low),
            Body,
        );
        row(
            "Sale line",
            before.line.to_string(),
            now.line.to_string(),
            Body,
        );
        row("Low − line", signed(before), signed(now), Heading);
    }

    fn plan_controls(&mut self, plan: &Plan, tape: &Tape, week: &Replay, day: &Day) {
        let n = week.candles.len();
        let done = plan.swaps.len() == tape.max_swaps;
        let (label, prompt) = if let Some(pair) = day.preview() {
            let change = day.candle.low - pair.before.low;
            let effect = match change.cmp(&0) {
                std::cmp::Ordering::Less => format!("fall by ${}", change.abs()),
                std::cmp::Ordering::Greater => format!("rise by ${change}"),
                std::cmp::Ordering::Equal => "stay the same".into(),
            };
            (
                "PICK A PARTNER",
                format!(
                    "This card's low would {effect}. Space swaps days {} and {}.",
                    pair.from + 1,
                    day.index + 1
                ),
            )
        } else if let Some(i) = plan.first {
            (
                "PICK A PARTNER",
                format!("Day {} picked. Use ← → to preview another day.", i + 1),
            )
        } else if done {
            (
                "READY TO REPLAY",
                "Enter to replay, or U to undo the swap.".into(),
            )
        } else if !plan.swaps.is_empty() {
            (
                "SWAP STAGED",
                "Enter to replay or pick another pair.".into(),
            )
        } else {
            (
                "PICK A DAY",
                format!("Press two day numbers (1–{n}) to swap, or Space to pick and preview."),
            )
        };
        let pairs = (0..tape.max_swaps)
            .map(|i| match plan.swaps.get(i) {
                Some(pair) => format!("[ {} ↔ {} ]", pair.a + 1, pair.b + 1),
                None if i == plan.swaps.len()
                    && let Some(from) = plan.first =>
                {
                    let target = if from == day.index {
                        "·".into()
                    } else {
                        (day.index + 1).to_string()
                    };
                    format!("[ {} ↔ {target} ]", from + 1)
                }
                None => "[ · ↔ · ]".into(),
            })
            .collect::<Vec<_>>()
            .join("  ");
        self.plan_line(label, format!(" {prompt}"), (Heading, pairs));
        let status = match (day.preview(), week.sale) {
            (Some(_), Some(i)) => format!("Current sale on day {}.", i + 1),
            (Some(_), None) => "No sale this week.".into(),
            (_, Some(i)) => format!("Margin sells on day {}.", i + 1),
            (_, None) => format!("Margin holds all {} tokens.", week.loan.tokens),
        };
        let end = match tape.finish {
            Finish::Bell { .. } => "Closing bell   ?".into(),
            Finish::Close if tape.goal == Goal::Bounce => {
                format!("Day {n} close   ${}", week.candles[n - 1].close)
            }
            Finish::Close => "Floor holds to expiry.".into(),
        };
        let ink = if week.sale.is_some() { Alert } else { Heading };
        let mut row = vec![(ink, format!("{status:<32}"))];
        row.extend(aligned(
            self.width - 32,
            (Net, sale_range(week)),
            (Net, end),
        ));
        self.rows.push(row);
        self.controls = if done {
            "[ENTER] replay   [U] undo   [← →] inspect   [H] hint   [V] bill".into()
        } else {
            let action = if day.preview().is_some() {
                "swap"
            } else if plan.first.is_some() {
                "unpick"
            } else {
                "pick"
            };
            format!("[← →] inspect   [Space] {action}   [U] undo   [R] reset   [H] hint   [V] bill")
        };
    }
}

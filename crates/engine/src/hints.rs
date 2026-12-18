//! Hint three is an executable edit of the visible draft. Neither the
//! recommended offer nor the swaps depend on which ending was drawn.
use crate::{
    Action::{self, *},
    Choice, Level, Money, Outlook, Phase, Plan, Puzzle, Round, Solution, Swap, Tape, usd,
};

impl Plan {
    /// A pair can be entered in either order. Preserve a matching half-pick
    /// only when all the completed swaps leading up to it also match.
    fn edits(&self, solution: Solution) -> Vec<Action> {
        let mut pairs = std::iter::once(solution.first)
            .chain(solution.second)
            .peekable();
        let kept = self
            .swaps
            .iter()
            .take_while(|&&s| {
                pairs
                    .next_if(|p| *p == s || (p.a == s.b && p.b == s.a))
                    .is_some()
            })
            .count();
        let mut keys = vec![Undo; self.swaps.len() - kept];
        if let Some(day) = self.first {
            if keys.is_empty()
                && let Some(s) = pairs.next_if(|p| p.a == day || p.b == day)
            {
                keys.push(Pick(if s.a == day { s.b } else { s.a }));
            } else {
                keys.push(Undo);
            }
        }
        keys.extend(pairs.flat_map(|p| [Pick(p.a), Pick(p.b)]));
        keys
    }
}

impl Round {
    /// Edits before the final confirmation. Prefer the shortest correction
    /// to an optimal plan, then the worked example when choices are tied.
    pub fn suggested(&self) -> Vec<Action> {
        let t = match &self.board.puzzle {
            Puzzle::Path(t) => t,
            Puzzle::Decision(d) => {
                let choice = d
                    .available_choices()
                    .into_iter()
                    .find(|&i| d.play(i).is_some_and(|r| r.efficient && r.miss.is_none()))
                    .expect("every desk has a solution");
                return vec![Pick(choice)];
            }
        };
        let preferred = match self.board.level {
            Level::Practice => (1, 2),
            Level::Bounce => (1, 5),
            Level::Gap => (1, 4),
            Level::Double => (1, 6),
            Level::Squeeze => (3, 7),
            Level::House => (1, 7),
            Level::Futures => (2, 5),
            Level::Bell => (5, 6),
            _ => unreachable!(),
        };
        let rank = |s: &Solution| {
            (
                (s.first.a + 1, s.first.b + 1) != preferred,
                s.second.is_some_and(|p| p != Swap { a: 2, b: 6 }),
            )
        };
        if let Phase::Arrange(plan) = &self.phase {
            // The chosen loan fixes cost. Search by swap count before undo
            // count, so a needless second swap never earns the last star.
            for limit in 1..=t.max_swaps {
                if let Some((_, keys)) = t
                    .plans(plan.offer, limit)
                    .map(|s| (s, plan.edits(s)))
                    .min_by_key(|(s, keys)| (keys.len(), rank(s)))
                {
                    return keys;
                }
            }
        }
        let s = t
            .solutions()
            .min_by_key(|s| (s.efficiency, rank(s)))
            .unwrap();
        let mut keys = vec![Pick(s.offer)];
        if matches!(self.phase, Phase::Arrange(_)) {
            // On forecast boards the revealed week can rule out a put.
            keys.insert(0, Retry);
            keys.push(Confirm);
            keys.extend(
                std::iter::once(s.first)
                    .chain(s.second)
                    .flat_map(|p| [Pick(p.a), Pick(p.b)]),
            );
        }
        keys
    }

    pub fn hint(&self) -> String {
        let n = self.step_hint.clamp(1, 3);
        if matches!(self.phase, Phase::Result(_)) {
            return "Press R to try again.".into();
        }
        if n < 3
            && let Some(hints) = self.board.hints
        {
            let opening = match (&self.board.puzzle, &self.phase) {
                (_, Phase::Choose(_)) => true,
                (Puzzle::Path(t), Phase::Arrange(p)) => t.loans.len() == 1 && !p.can_undo(),
                _ => false,
            };
            if opening {
                return hints[n - 1].into();
            }
        }
        if let (Puzzle::Path(t), Phase::Arrange(plan)) = (&self.board.puzzle, &self.phase) {
            let replay = t.play(plan.offer, &plan.swaps).unwrap();
            let day = replay.critical_day();
            let c = replay.candles[day];
            if n == 1 {
                return format!(
                    "Day {} dips to ${}. The sale line is {}.",
                    day + 1,
                    c.low,
                    usd(c.line)
                );
            }
            let keys = self.suggested();
            if n == 3 {
                return instructions(&keys);
            }
            return tradeoff(plan, &replay.candles, &keys);
        }
        if n < 3
            && let Puzzle::Path(t) = &self.board.puzzle
        {
            return offer_hint(t, n);
        }
        let Pick(i) = self.suggested()[0] else {
            unreachable!()
        };
        match &self.board.puzzle {
            Puzzle::Decision(d) => {
                let detail = match d.choices()[i] {
                    Choice::Limit(price) if *d != crate::Desk::BuyBack => format!(
                        "{} / {} tokens = ${price}. ",
                        usd(d.bid_market().unwrap().preview_bid(price).unwrap().price),
                        d.loan().tokens
                    ),
                    Choice::Limit(price) => format!("Bid ${price}. "),
                    Choice::Fund { loan, .. } => format!("{} is due. ", usd(loan.due())),
                    _ => String::new(),
                };
                format!("{detail}Choose {}.", i + 1)
            }
            Puzzle::Path(t) => format!("Choose the ${} put.", t.loans[i].strike),
        }
    }
}

fn offer_hint(t: &Tape, n: usize) -> String {
    let Some(Outlook::Bell { low, high }) = t.outlook() else {
        unreachable!()
    };
    let (cash, pay) = t.limits();
    if n == 1 {
        if let (Some(c), Some(p)) = (cash, pay) {
            return format!(
                "Check row 1. Need {} today and {} from the put at ${low}.",
                usd(c),
                usd(p)
            );
        }
        if let Some(p) = pay {
            return format!("Check row 1. The put must pay {} at ${low}.", usd(p));
        }
        return format!("Compare the averages at ${low} and ${high}. Start with row 1.");
    }
    if let Some(c) = cash {
        return format!(
            "Row 3 leaves {} today. You need {}. Compare the others.",
            usd(t.loans[2].cash()),
            usd(c)
        );
    }
    let [a, b] = [t.loans[1], t.loans[2]];
    let [x, y] = [a, b].map(|loan| t.average(loan).unwrap());
    if x >= Money::ZERO && y >= Money::ZERO {
        return format!(
            "On average the ${} put costs you {}, the ${} put {}.",
            a.strike,
            usd(x),
            b.strike,
            usd(y)
        );
    }
    let effect = |v| {
        if v < Money::ZERO {
            format!("leaves you {} ahead", usd(Money::ZERO - v))
        } else {
            format!("costs you {}", usd(v))
        }
    };
    format!(
        "On average the ${} put {}. The ${} put {}.",
        a.strike,
        effect(x),
        b.strike,
        effect(y)
    )
}

fn undo_keys(count: usize) -> &'static str {
    match count {
        1 => "Press U",
        2 => "Press U twice",
        _ => unreachable!("at most two edits"),
    }
}

fn tradeoff(plan: &Plan, days: &[crate::Candle], keys: &[Action]) -> String {
    match keys {
        [] => "This order already works. Press Enter.".into(),
        [Retry, ..] => "This put cannot meet the goal. Press R to choose another.".into(),
        [Undo, ..] => {
            let n = keys.iter().take_while(|&&k| k == Undo).count();
            let (what, cancel) = match (n, plan.first) {
                (1, Some(_)) => ("That pick does not", "it"),
                (1, None) => ("Your swap does not", "it"),
                (_, Some(_)) => ("That pick and swap do not", "both"),
                (_, None) => ("Your swaps do not", "both"),
            };
            format!(
                "{what} lead to the best answer. {} to undo {cancel}.",
                undo_keys(n)
            )
        }
        [Pick(i), Pick(j), ..] if keys.len().is_multiple_of(2) => {
            let (a, b) = (days[*i], days[*j]);
            if b.card.change > 0 && b.card.change > a.card.change {
                format!(
                    "Move the ${} gain on day {} earlier to lift the dip.",
                    b.card.change,
                    j + 1
                )
            } else if a.card.change < 0 && a.card.change < b.card.change {
                format!(
                    "Move day {} earlier, before the loss on day {}.",
                    j + 1,
                    i + 1
                )
            } else if a.open > b.open {
                format!("Move day {} earlier, while the price is higher.", j + 1)
            } else {
                format!(
                    "Move day {} later. Its change and dip move together.",
                    i + 1
                )
            }
        }
        [Pick(_), ..] => {
            "Keep your first pick. Choose a partner that changes where the dip starts.".into()
        }
        _ => unreachable!(),
    }
}

fn instructions(mut keys: &[Action]) -> String {
    let mut parts = Vec::new();
    if let [Retry, Pick(offer), Confirm, rest @ ..] = keys {
        parts.push(format!(
            "Press R, choose offer {} and press Enter",
            offer + 1
        ));
        keys = rest;
    }
    let undo = keys.iter().take_while(|&&k| k == Undo).count();
    if undo > 0 {
        parts.push(undo_keys(undo).into());
        keys = &keys[undo..];
    }
    if keys.len() % 2 == 1
        && let [Pick(day), rest @ ..] = keys
    {
        parts.push(format!("pick day {}", day + 1));
        keys = rest;
    }
    for pair in keys.as_chunks::<2>().0 {
        let [Pick(a), Pick(b)] = pair else {
            unreachable!()
        };
        parts.push(format!("swap days {} and {}", a + 1, b + 1));
    }
    if parts.is_empty() || keys.is_empty() && undo > 0 {
        parts.push("press Enter".into());
    }
    let mut text = parts.join(", then ");
    text[..1].make_ascii_uppercase();
    text + "."
}

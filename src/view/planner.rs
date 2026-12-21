use super::*;
use floor_engine::{Goal, Plan, Tape};
impl Sheet {
    pub(super) fn plan(&mut self, a: &App, t: &Tape, p: &Plan) {
        let r = t.play(p.offer, &p.swaps).unwrap();
        let bounce = t.goal == Goal::Bounce;
        let focus = a.focused_day(&r);
        let step = t.loans.len() > 1;
        if step {
            self.rule("STEP 2 OF 3   KEEP THE ORDINARY LOAN ALIVE")
        } else {
            self.rule(if bounce {
                "CATCH A REBOUND"
            } else {
                "KEEP YOUR TOKENS"
            })
        }
        if bounce {
            self.para(Body, "The ordinary loan sells the borrower's tokens as soon as the price touches the sale line.");
        } else if step || t.goal == Goal::Practice {
            self.para(Body, "You took the same loan twice, once as an ordinary loan and once on Floor. Floor cannot sell early. Keep the ordinary loan alive too.");
        } else {
            self.para(Body, "Touch the sale line even once and the ordinary loan sells your tokens. Floor never sells early.");
        }
        self.goal(if bounce {
            "Swap days to trigger a sale on a day that ends above the line."
        } else {
            "Swap days so every price stays above the sale line."
        });
        if step {
            self.para(Net, "Swaps cannot change your put cost or the final price.")
        }
        let i = r.critical_day();
        let c = r.candles[i];
        let safe = r.sale.is_none();
        let message = if bounce && r.miss.is_none() {
            format!(
                "Day {} sells at {} and recovers to ${}. Press Enter.",
                i + 1,
                usd(c.line),
                c.close
            )
        } else if safe && !bounce {
            format!(
                "SAFE. Day {} is closest, {} above the line. Press Enter.",
                i + 1,
                usd(r.gap())
            )
        } else {
            format!(
                "{}Day {} dips to ${}, {} the {} line.",
                if bounce { "" } else { "PROBLEM  " },
                i + 1,
                c.low,
                charts::clearance(c.clearance()),
                usd(c.line)
            )
        };
        let selected = r.candles[focus];
        let info = format!(
            "Day {} opens at ${}, dips to ${}, ends at ${}.",
            focus + 1,
            selected.open,
            selected.low,
            selected.close
        );
        let details = |s: &mut Sheet| {
            s.para(if safe != bounce { Win } else { Heading }, &message);
            if a.inspect.is_some() || p.first.is_some() {
                s.para(Body, &info)
            }
            if let Some((low, high)) = charts::bounds(t.finish) {
                s.para(
                    Net,
                    &format!("After day 7 the price jumps once more, to ${low} or ${high}."),
                )
            }
            let mut status = format!("Swaps {}/{}", p.swaps.len(), t.max_swaps);
            for pair in &p.swaps {
                status.push_str(&format!("   {} ↔ {}", pair.a + 1, pair.b + 1))
            }
            if let Some(day) = p.first {
                status.push_str(&format!("   Day {} + which day?", day + 1))
            }
            s.line(Bright, status);
        };
        if self.width >= WIDE {
            self.gap();
            self.columns(59, self.remaining(), |left, right| {
                left.week(&r, t, Some(focus), None, (left.height - 5).clamp(5, 14));
                right.rule("YOUR WEEK");
                right.space();
                details(right);
                if a.inspect.is_some() && right.remaining() >= 6 {
                    right.rows.extend(plot::day_chart(
                        selected,
                        r.sale == Some(focus),
                        right.width,
                        6,
                    ))
                }
            });
        } else {
            let mut tail = Sheet {
                width: self.width,
                ..Default::default()
            };
            details(&mut tail);
            let hint = if a.round.step_hint > 0 { 2 } else { 0 };
            let h = self
                .remaining()
                .saturating_sub(tail.rows.len() + 3 + hint)
                .clamp(4, 12);
            self.week(&r, t, Some(focus), None, h);
            self.rows.extend(tail.rows);
        }
        let mut keys = vec![];
        if p.can_pick(t) {
            keys.push(format!("1-{} pick", t.cards.len()));
            keys.push("←→ inspect".into());
            keys.push("Space pick".into())
        }
        if p.can_undo() {
            keys.push("U undo".into())
        }
        if p.can_confirm() {
            keys.push("Enter run".into())
        }
        self.controls = keys.join("  ");
    }
}

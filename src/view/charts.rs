use super::*;
use floor_engine::{Finish, Goal, Money, Replay};
pub(super) fn clearance(gap: Money) -> String {
    match gap.cmp(&Money::ZERO) {
        std::cmp::Ordering::Less => format!("{} below", usd(Money::ZERO - gap)),
        std::cmp::Ordering::Greater => format!("{} above", usd(gap)),
        std::cmp::Ordering::Equal => "on".to_owned(),
    }
}

pub(super) fn bounds(finish: Finish) -> Option<(i32, i32)> {
    match finish {
        Finish::Close => None,
        Finish::Bell { low, high, .. } => Some((low, high)),
    }
}

impl Sheet {
    pub(super) fn week(
        &mut self,
        r: &Replay,
        t: &floor_engine::Tape,
        focus: Option<usize>,
        visible: Option<usize>,
        height: usize,
    ) {
        let result = visible.is_some();
        let show_put = result && !matches!(t.goal, Goal::Practice | Goal::Bounce);
        let n = r.candles.len();
        let finals = bounds(t.finish);
        let columns = plot::Columns::new(self.width, n + usize::from(result && finals.is_some()));
        self.rows.push(columns.row("DAY", |i, w| {
            let text = if i == n {
                "Final".into()
            } else {
                format!("{}", i + 1)
            };
            vec![(
                if focus == Some(i) { Selected } else { Net },
                format!("{text:^w$}"),
            )]
        }));
        let p = plot::Plot {
            replay: r,
            columns,
            scale: plot::Scale::new(r, if result { finals } else { None }, height, show_put),
            visible: visible.unwrap_or(n),
        };
        if result {
            self.rows.extend(p.candles());
            self.line(
                Body,
                if finals.is_some() {
                    "█ open to close   ▼ lowest price   <*> final price"
                } else {
                    "█ open to close   ▼ lowest price   X sale"
                },
            );
            self.para(
                Net,
                &format!(
                    "┄┄ sale line ends at {}. Touch it and the loan sells.",
                    usd(r.candles.last().unwrap().line)
                ),
            );
            if show_put {
                self.para(
                    Net,
                    &format!(
                        "══ put strike ${}. A lower final price pays you.",
                        r.loan.strike
                    ),
                );
            }
        } else {
            self.rows.extend(p.trace(focus));
            self.rows.push(columns.row("CHANGE $", |i, w| {
                vec![(
                    if focus == Some(i) { Selected } else { Body },
                    format!("{:^w$}", format!("{:+}", r.candles[i].card.change)),
                )]
            }));
            self.line(
                Net,
                "◆ close   ▼ lowest price that day   X ordinary loan sells",
            );
        }
    }
}
pub(super) fn sale_range(r: &Replay) -> String {
    format!(
        "80% LTV   {} → {}",
        r.candles[0].line,
        r.candles.last().unwrap().line
    )
}

use super::{Ink::*, Sheet, plot::Diagram};
use floor_engine::auction::{Auction, Sale};
pub(super) fn clock(seconds: i64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl Sheet {
    pub(super) fn ask_steps(&mut self, market: floor_engine::auction::Auction, steps: usize) {
        let duration = market.curve.seconds();
        let mut curve = Diagram::new(self.width, steps);
        let x = |i| 6 + i * (self.width - 8) / steps;
        for i in 0..steps {
            let from = if i == 0 { '◆' } else { '└' };
            let to = if i + 1 == steps { '◆' } else { '┐' };
            let segment = format!("{from}{}{to}", "─".repeat(x(i + 1) - x(i) - 1));
            curve.label(
                x(i),
                i,
                if i + 1 == steps { Heading } else { Line },
                &segment,
            );
        }
        curve.label(0, 0, Heading, &market.unit_ask(0).to_string());
        curve.label(
            0,
            steps - 1,
            Heading,
            &market.unit_ask(duration).to_string(),
        );
        self.rows.extend(curve.rows());
        self.split(
            (Net, "      00:00".into()),
            (Net, format!("{}:00", duration / 60)),
        );
    }
}
pub(super) fn ask_curve(
    width: usize,
    height: usize,
    market: Auction,
    fill: Option<Sale>,
) -> Diagram {
    let mut chart = Diagram::new(width, height);
    let first = 6;
    let last = width - 2;
    let span = last - first;
    let axis = height - 2;
    let duration = market.curve.seconds();
    let top = market.ask(0).micros();
    let range = top - market.ask(duration).micros();
    // Two bands per cell preserve the direction of the curve in short panes.
    let band = |price| ((top - price) * (2 * axis - 1) as i64 + range / 2) / range;
    for y in 0..axis {
        chart.dot(first - 1, y, Dim, '│');
    }
    chart.label(0, 0, Dim, &market.unit_ask(0).to_string());
    chart.label(0, axis - 1, Dim, &market.unit_ask(duration).to_string());
    chart.label(first - 1, axis, Dim, &format!("└{}┘", "─".repeat(span)));
    chart.label(first - 1, axis + 1, Dim, "00:00");
    chart.label(last - 3, axis + 1, Dim, &clock(duration));

    let target = fill.map(|sale| {
        let x = first + ((sale.seconds * span as i64 + duration / 2) / duration) as usize;
        let y = band(sale.price.micros()) as usize / 2;
        chart.label(0, y, Bright, &market.unit_ask(sale.seconds).to_string());
        chart.label(first, y, Net, &"┄".repeat(span + 1));
        for row in y + 1..axis {
            chart.dot(x, row, Net, '┊');
        }
        chart.dot(x, axis, Net, '┴');
        // A limit at the opening ask can fill at 00:00. Give the
        // selected tick precedence where it crowds the opening label.
        if x < first + 8 {
            chart.label(first - 1, axis + 1, Dim, "     ");
            if x >= first + 3 {
                chart.dot(first - 1, axis + 1, Dim, '0');
            }
        }
        chart.label(x - 2, axis + 1, Bright, &clock(sale.seconds));
        (x, y)
    });
    for i in 0..=span {
        let t = duration * i as i64 / span as i64;
        let h = band(market.ask(t).micros()) as usize;
        chart.dot(
            first + i,
            h / 2,
            Line,
            if h.is_multiple_of(2) { '▀' } else { '▄' },
        );
    }
    if let Some((x, y)) = target {
        chart.label(
            if x < first + 14 { x + 6 } else { first + 1 },
            y,
            Net,
            " SALE PRICE ",
        );
        chart.dot(x, y, Selected, '◆');
    }
    chart
}

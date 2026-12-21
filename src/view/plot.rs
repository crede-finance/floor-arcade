//! Geometry for the price diagrams. The scale uses the public price range,
//! never the choice between two possible closing prints.
use super::{Ink, Ink::*, Row};
use floor_engine::{Candle, Money, Replay};

pub(super) const GUTTER: usize = 10;

/// All card edges, prices and chart samples use the same column boundaries.
/// Spreading the remainder avoids losing almost a full day on narrow panes.
#[derive(Clone, Copy)]
pub(super) struct Columns {
    span: usize,
    count: usize,
}

impl Columns {
    pub fn new(width: usize, count: usize) -> Self {
        Self {
            span: width - GUTTER,
            count,
        }
    }

    pub fn width(self, i: usize) -> usize {
        (i + 1) * self.span / self.count - i * self.span / self.count
    }

    pub fn row(self, title: &str, cell: impl Fn(usize, usize) -> Row) -> Row {
        let mut row = vec![(Body, format!("{title:<9}│"))];
        row.extend((0..self.count).flat_map(|i| cell(i, self.width(i))));
        row
    }
}

/// A day can be only cents from a sale even when one terminal row spans
/// several dollars. Reserve a separate band for the boundary and quantize
/// prices on either side using the exact daily trigger.
pub(super) struct Scale {
    pub high: i32,
    pub low: i32,
    pub sale: usize,
    put: Option<(i32, usize)>,
    rows: usize,
    span: i64,
}

impl Scale {
    pub fn new(r: &Replay, bell: Option<(i32, i32)>, rows: usize, include_put: bool) -> Self {
        let (lo, hi) = bell.unwrap_or((180, 180));
        let high = r
            .candles
            .iter()
            .map(|c| c.open.max(c.close))
            .max()
            .unwrap()
            .max(hi);
        let low = r.candles.iter().map(|c| c.low).min().unwrap().min(lo);
        let low = if include_put {
            low.min(r.loan.strike)
        } else {
            low
        };
        let line = r.candles[0].line;
        let base = Money::dollars(low).min(line);
        let span = (Money::dollars(high) - base).micros().max(1);
        let mut scale = Self {
            low,
            high,
            rows,
            sale: 0,
            put: None,
            span,
        };
        let crossed =
            r.candles.iter().any(|c| c.clearance() <= Money::ZERO) || Money::dollars(low) < line;
        scale.sale = scale.band(line).clamp(2, rows - 1 - usize::from(crossed));
        if include_put {
            // Reserve a row between the two lines, and one above/below
            // them for prices beyond both. Use only public bounds here.
            let strike = r.loan.strike;
            let price = Money::dollars(strike);
            let band = if price > line {
                scale.sale = scale.sale.max(3);
                scale.band(price).clamp(1, scale.sale - 2)
            } else {
                let bottom = rows - 1 - usize::from(low < strike);
                scale.sale = scale.sale.min(bottom - 2);
                scale.band(price).clamp(scale.sale + 2, bottom)
            };
            scale.put = Some((strike, band));
        }
        scale
    }

    fn band(&self, price: Money) -> usize {
        let distance = (Money::dollars(self.high) - price).micros().max(0);
        ((distance * (self.rows - 1) as i64 + self.span / 2) / self.span) as usize
    }

    pub fn price(&self, dollars: i32, line: Money) -> usize {
        let price = Money::dollars(dollars);
        let mut band = self.band(price);
        if let Some((strike, put)) = self.put {
            band = match dollars.cmp(&strike) {
                std::cmp::Ordering::Greater => band.min(put - 1),
                std::cmp::Ordering::Equal => put,
                std::cmp::Ordering::Less => band.max(put + 1),
            };
        }
        match price.cmp(&line) {
            std::cmp::Ordering::Greater => band.min(self.sale - 1),
            std::cmp::Ordering::Equal => self.sale,
            std::cmp::Ordering::Less => band.max(self.sale + 1).min(self.rows - 1),
        }
    }

    fn label(&self, y: usize, r: &Replay) -> Row {
        if y == self.sale {
            return vec![(Selected, "SALE LINE".into()), (Line, "├".into())];
        }
        if let Some((strike, row)) = self.put
            && row == y
        {
            return vec![(Net, format!("PUT ${strike:<4}│"))];
        }
        let open = &r.candles[0];
        let label = if y == self.price(open.open, open.line) {
            format!("${} OPEN", open.open)
        } else if y == 0 {
            format!("${}", self.high)
        } else if y == self.price(self.low, open.line) {
            format!("${}", self.low)
        } else {
            String::new()
        };
        vec![(Net, format!("{label:<9}│"))]
    }
}

#[derive(Clone, Copy)]
struct Pixel(Ink, char);

fn append(row: &mut Row, Pixel(color, symbol): Pixel) {
    if let Some((ink, run)) = row.last_mut()
        && *ink == color
    {
        run.push(symbol);
    } else {
        row.push((color, symbol.to_string()));
    }
}

/// Curves, cursors and labels can share a cell. Paint them in that order
/// and coalesce like-colored cells before sending them to the terminal.
pub(super) struct Diagram(Vec<Vec<Pixel>>);

impl Diagram {
    pub fn new(width: usize, height: usize) -> Self {
        Self(vec![vec![Pixel(Body, ' '); width]; height])
    }

    pub fn dot(&mut self, x: usize, y: usize, ink: Ink, c: char) {
        self.0[y][x] = Pixel(ink, c);
    }

    pub fn label(&mut self, x: usize, y: usize, ink: Ink, text: &str) {
        for (i, c) in text.chars().enumerate() {
            self.dot(x + i, y, ink, c);
        }
    }

    pub fn rows(self) -> impl Iterator<Item = Row> {
        self.0.into_iter().map(|pixels| {
            let mut row = vec![];
            for pixel in pixels {
                append(&mut row, pixel);
            }
            row
        })
    }
}

/// One card starts at yesterday's close. A wick travels down the left leg,
/// across the low and up the right leg. An ordinary move only needs one leg.
struct Trace {
    open: usize,
    low: usize,
    close: usize,
    wick: bool,
    ink: Ink,
    sold: bool,
}

impl Trace {
    fn new(scale: &Scale, c: &Candle, sold: bool) -> Self {
        Self {
            open: scale.price(c.open, c.line),
            low: scale.price(c.low, c.line),
            close: scale.price(c.close, c.line),
            wick: c.card.wick > 0,
            ink: if c.close >= c.open { Up } else { Body },
            sold,
        }
    }

    fn pixel(&self, x: usize, y: usize, width: usize, on_line: bool) -> Option<Pixel> {
        let middle = (width - 1) / 2;
        let left = if self.wick { width / 5 } else { middle };
        let right = if self.wick { width - 1 - left } else { middle };
        if x == width - 1 && y == self.close {
            return Some(Pixel(Bright, '◆'));
        }
        if self.wick && x == middle && y == self.low {
            return Some(Pixel(Bright, '▼'));
        }
        // Only the first descent can end the loan, even if it recovers and
        // crosses the threshold again in the very same column.
        if self.sold && on_line && x == left {
            return Some(Pixel(Selected, 'X'));
        }
        let (a, b, pivot) = if self.wick && x <= middle {
            (self.open, self.low, left)
        } else if self.wick {
            (self.low, self.close, right)
        } else {
            (self.open, self.close, middle)
        };
        let symbol = if x == pivot && a != b && (a.min(b)..=a.max(b)).contains(&y) {
            match (y == a, y == b, a < b) {
                (true, _, true) => '┐',
                (true, _, false) => '┘',
                (_, true, true) => '└',
                (_, true, false) => '┌',
                _ if on_line => '┼',
                _ => '│',
            }
        } else if y == (if x < pivot { a } else { b }) {
            '─'
        } else {
            return None;
        };
        let ink = if self.wick && (left..=right).contains(&x) {
            Line
        } else {
            self.ink
        };
        Some(Pixel(ink, symbol))
    }
}

/// Use the same legs, sale marker and close as the week, on a local scale.
/// Give distinct prices distinct rows before distributing the remaining
/// space by distance. Even a low a few cents above the line needs to be
/// visibly safe, with room for its label underneath.
pub(super) fn day_chart(
    c: Candle,
    sold: bool,
    width: usize,
    height: usize,
) -> impl Iterator<Item = Row> {
    let [open, low, close] = [c.open, c.low, c.close].map(Money::dollars);
    let mut prices = vec![open, low, close, c.line];
    prices.sort_unstable_by(|a, b| b.cmp(a));
    prices.dedup();
    let intervals = prices.len() - 1;
    let span = (prices[0] - prices[intervals]).micros().max(1);
    let room = height - 2;
    let step = if room >= 2 * intervals { 2 } else { 1 };
    let label_gap = usize::from(step == 1 && low > c.line);
    let spare = (room - step * intervals - label_gap) as i64;
    let y = |price| {
        let rank = prices.iter().position(|&p| p == price).unwrap();
        let distance = (prices[0] - price).micros();
        rank * step
            + ((distance * spare + span / 2) / span) as usize
            + if price < low { label_gap } else { 0 }
    };
    let trace = Trace {
        open: y(open),
        low: y(low),
        close: y(close),
        wick: c.card.wick > 0,
        ink: Heading,
        sold,
    };
    let line = y(c.line);
    let mut plot = Diagram::new(width, height);
    let gap = width - c.line.to_string().len() - 11;
    plot.label(
        0,
        line,
        Line,
        &format!("{} {} SALE LINE", c.line, "┄".repeat(gap)),
    );
    plot.label(0, trace.open, Heading, &format!("${} OPEN", c.open));
    plot.label(
        width - 10,
        trace.close,
        Heading,
        &format!("CLOSE ${}", c.close),
    );
    let span = width - 21;
    for row in 0..height {
        for x in 0..span {
            if let Some(Pixel(ink, ch)) = trace.pixel(x, row, span, row == line) {
                plot.dot(10 + x, row, ink, ch);
            }
        }
    }
    plot.label(
        width / 2 - 5,
        trace.low + 1,
        Bright,
        &format!("LOWEST ${}", c.low),
    );
    plot.rows()
}

pub(super) struct Plot<'a> {
    pub replay: &'a Replay,
    pub columns: Columns,
    pub scale: Scale,
    pub visible: usize,
}

impl Plot<'_> {
    pub fn trace(&self, focus: Option<usize>) -> Vec<Row> {
        let traces: Vec<_> = self
            .replay
            .candles
            .iter()
            .enumerate()
            .map(|(i, c)| Trace::new(&self.scale, c, self.replay.sale == Some(i)))
            .collect();
        self.render(|i, x, y, width, on_line| {
            let pixel = traces[i].pixel(x, y, width, on_line);
            if Some(i) != focus {
                return pixel;
            }
            match pixel {
                Some(Pixel(Selected, _)) => pixel,
                Some(Pixel(_, symbol)) => Some(Pixel(Bright, symbol)),
                None if !on_line && (x == 0 || x + 1 == width) => Some(Pixel(Ghost, '┊')),
                None => None,
            }
        })
    }

    pub fn candles(&self) -> Vec<Row> {
        let r = self.replay;
        self.render(|i, x, y, width, on_line| {
            let c = r.candles[i];
            let sold = r.sale == Some(i);

            let center = (width - 1) / 2;
            let distance = center.abs_diff(x);
            let top = self.scale.price(c.open.max(c.close), c.line);
            let bottom = self.scale.price(c.open.min(c.close), c.line);
            let low = self.scale.price(c.low, c.line);
            let ink = if c.close >= c.open { Up } else { Down };
            if sold && on_line && distance <= 1 {
                Some(Pixel(Selected, if distance == 0 { 'X' } else { ' ' }))
            } else if c.card.wick > 0 && distance == 0 && y == low {
                // A short wick may share a price band with its candle body.
                Some(Pixel(ink, '▼'))
            } else if (top..=bottom).contains(&y) && distance <= (width / 5).clamp(1, 3) {
                Some(Pixel(ink, '█'))
            } else if distance == 0 && (bottom..low).contains(&y) {
                Some(Pixel(ink, '│'))
            } else {
                None
            }
        })
    }

    fn render(
        &self,
        pixel: impl Fn(usize, usize, usize, usize, bool) -> Option<Pixel>,
    ) -> Vec<Row> {
        let r = self.replay;
        (0..self.scale.rows)
            .map(|y| {
                let on_line = y == self.scale.sale;
                let put = self.scale.put.is_some_and(|(_, row)| row == y);
                let rule = if put {
                    Pixel(Net, '═')
                } else {
                    Pixel(Line, '┄')
                };
                let mut row = self.scale.label(y, r);
                for i in 0..self.columns.count {
                    let width = self.columns.width(i);
                    if i == r.candles.len() {
                        let print = if i < self.visible
                            && y == self.scale.price(r.price, r.candles[i - 1].line)
                        {
                            "<*>"
                        } else {
                            ""
                        };
                        row.push((Bright, format!("{print:^width$}")));
                        continue;
                    }
                    let bg = if on_line || put {
                        rule
                    } else {
                        Pixel(Dim, ' ')
                    };
                    for x in 0..width {
                        let dot = (i < self.visible)
                            .then(|| pixel(i, x, y, width, on_line))
                            .flatten();
                        append(&mut row, dot.unwrap_or(bg));
                    }
                }
                row
            })
            .collect()
    }
}

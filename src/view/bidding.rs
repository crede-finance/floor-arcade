//! The cursor marks when a limit first covers the ask. The real auction
//! includes the rival and resolves only after the player commits.
use super::{Ink::*, Sheet, desk::lot_digits, plot::Diagram, usd};
use floor_engine::{
    Choice, DAYS, Desk,
    auction::{Auction, Bid, Sale},
};

pub(super) fn clock(seconds: i64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

// The curve and the list must agree to the second. Resolve each limit once,
// independently of the rival, without booking a sale or a loss.
#[derive(Clone, Copy)]
enum Preview {
    Repay,
    Walk,
    Bid { limit: i32, fill: Option<Sale> },
}

impl Preview {
    fn new(market: Auction, choice: Choice) -> Self {
        match choice {
            Choice::Repay => Self::Repay,
            Choice::Walk => Self::Walk,
            Choice::Limit(limit) => Self::Bid {
                limit,
                fill: market.clear(&[Bid { arrival: 0, limit }]),
            },
            Choice::Fund { .. } | Choice::Borrow { .. } => {
                unreachable!("only bidding desks have a market")
            }
        }
    }
}

impl Sheet {
    pub(super) fn wide_bids(&mut self, desk: Desk, market: Auction, index: usize) {
        let options: Vec<_> = desk
            .choices()
            .into_iter()
            .map(|c| Preview::new(market, c))
            .collect();
        let choice = options[index];
        let rival = desk.rival_limit().expect("a bidding desk has a rival");
        let buy_back = desk == Desk::BuyBack;
        self.line(Body, if buy_back {
            "You have 6h to repay. If you default, you can bid against another buyer for all 100 tokens."
        } else {
            "The borrower defaulted after 6h of grace. The first buyer to meet the falling ask takes all 100 tokens."
        });
        self.gap();
        let repay = matches!(choice, Preview::Repay);
        // Even at 24 rows the debt, held put and conditional fill stay visible.
        let room = self.remaining();
        let rule = room >= 18;
        let space = room >= 21;
        let height = (room - 3 - usize::from(rule) - usize::from(space)).min(24);
        self.columns(62, height, |curve, bids| {
            if repay {
                curve.repay_in_grace(market);
            } else {
                curve.split(
                    (Selected, " DUTCH AUCTION ".into()),
                    (
                        Net,
                        format!("ASK PER TOKEN   /   {} MIN", market.curve.seconds() / 60),
                    ),
                );
                curve.space_at(14);
                let fill = match choice {
                    Preview::Bid { fill, .. } => fill,
                    Preview::Repay | Preview::Walk => None,
                };
                let height = height - curve.rows.len() - usize::from(height >= 17);
                curve
                    .rows
                    .extend(ask_curve(curve.width, height, market, fill).rows());
            }
            bids.bid_list(market, &options, index, rival, buy_back);
        });
        if rule {
            self.separator();
        }
        self.auction_terms(market, repay);
        if space {
            self.space();
        }
        let note = match choice {
            Preview::Repay => {
                "Repay the full amount in grace to keep your tokens and claim the put.".into()
            }
            Preview::Walk => {
                "After default the winning bidder gets the tokens. You have no bid.".into()
            }
            Preview::Bid {
                limit,
                fill: Some(_),
            } => format!(
                "◆ Your bid can fill when the ask drops to ${limit} if the lot is still for sale."
            ),
            Preview::Bid { fill: None, .. } => format!(
                "The ask stops at {}. It never reaches your limit.",
                market.unit_ask(market.curve.seconds())
            ),
        };
        self.split((Heading, note), (Dim, "TIME   /   MM:SS".into()));
        let action = if buy_back { "commit" } else { "place bid" };
        self.controls = format!(
            "1–{} or ↑↓ select   [ENTER] {action}   [H] hint   [V] bill",
            options.len()
        );
    }

    fn bid_list(
        &mut self,
        market: Auction,
        options: &[Preview],
        index: usize,
        rival: i32,
        buy_back: bool,
    ) {
        let tokens = market.loan.tokens;
        let title = if buy_back {
            " YOUR CHOICE "
        } else {
            " YOUR BID "
        };
        let subtitle = if buy_back {
            "BIDS FOLLOW DEFAULT"
        } else {
            "STANDING LIMIT"
        };
        self.split((Selected, title.into()), (Net, subtitle.into()));
        self.space_at(14);
        match options[index] {
            Preview::Bid { limit, .. } => {
                let lot = (limit * tokens).to_string();
                let notes = [
                    (Net, "LOT LIMIT  /  USD".to_owned()),
                    (Body, String::new()),
                    (Heading, format!("${limit} × {tokens} tokens")),
                    (Body, String::new()),
                    (Body, format!("Rival bids ${rival} per token")),
                ];
                for (i, note) in notes.into_iter().enumerate() {
                    let digits = lot_digits(&lot, i);
                    self.rows
                        .push(vec![(Bright, format!(" {digits:<19}")), note]);
                }
            }
            Preview::Repay | Preview::Walk => {
                let (name, impact) = if matches!(options[index], Preview::Repay) {
                    ("REPAY IN GRACE", "Keep all tokens. No auction.")
                } else {
                    ("DEFAULT AND WALK", "Give up all tokens. No bid.")
                };
                self.line(Heading, name);
                self.line(Body, impact);
                self.space();
                self.line(Net, "If you default and bid instead");
                self.line(Body, format!("A rival waits at ${rival} per token."));
            }
        }
        self.space_at(17);
        if self.height >= 15 {
            self.separator();
        }
        let tail = self.width - 22;
        let (label, time) = if buy_back {
            ("ACTION / BID", "ASK AT LIMIT")
        } else {
            ("PER TOKEN", "EARLIEST FILL")
        };
        self.line(Net, format!("  KEY{label:>14}{time:>tail$}"));
        for (i, pick) in options.iter().enumerate() {
            if i > 0 {
                self.space_at(21);
            }
            let (action, when) = match *pick {
                Preview::Repay => ("Repay".into(), "In grace".into()),
                Preview::Walk => ("Walk away".into(), "No bid".into()),
                Preview::Bid { limit, fill } => (
                    format!("${limit}"),
                    fill.map_or_else(|| "Below minimum".into(), |s| clock(s.seconds)),
                ),
            };
            let mark = if i == index { '>' } else { ' ' };
            self.choice(
                i == index,
                format!("{mark} [{}]{action:>14}{when:>tail$}", i + 1),
            );
        }
        self.space_at(16);
        self.split(
            (Dim, "Minimum ask".into()),
            (
                Heading,
                format!("{} per token", market.unit_ask(market.curve.seconds())),
            ),
        );
    }

    // Until the borrower defaults, a falling price curve would suggest
    // someone could already take the lot during the grace period.
    fn repay_in_grace(&mut self, market: Auction) {
        let loan = market.loan;
        self.split(
            (Selected, " REPAY IN GRACE ".into()),
            (Net, "BEFORE DEFAULT".into()),
        );
        self.space();
        self.split(
            (Body, "Full bill up front".into()),
            (Heading, usd(loan.due())),
        );
        self.split(
            (Body, "Claim the paid put".into()),
            (Heading, usd(market.put)),
        );
        self.separator();
        self.split(
            (Heading, "Net outlay".into()),
            (Bright, usd(loan.due() - market.put)),
        );
        self.space();
        self.rule("AFTER DEFAULT");
        self.line(Body, "A Dutch auction opens for the whole lot.");
        self.line(Body, "To keep the tokens you must win the auction.");
    }

    fn auction_terms(&mut self, market: Auction, repay: bool) {
        let loan = market.loan;
        let title = if repay { "PUT PAID" } else { "PUT HELD" };
        let note = if repay {
            "Claim after repayment."
        } else {
            "Released only when the lot sells."
        };
        self.columns(55, 2, |debt, put| {
            debt.line(Net, "Principal            Interest            Total due");
            debt.rows.push(vec![
                (Heading, format!("{:<17}", usd(loan.principal))),
                (Dim, "+   ".into()),
                (Heading, format!("{:<16}", usd(loan.interest(DAYS)))),
                (Dim, "=   ".into()),
                (Bright, usd(loan.due())),
            ]);
            put.rows.push(vec![
                (Net, format!("{title:<13}")),
                (
                    Body,
                    format!(
                        "${} strike   /   ${} settlement",
                        loan.strike, market.reference
                    ),
                ),
            ]);
            put.rows.push(vec![
                (Bright, format!("{:<13}", usd(market.put))),
                (Body, note.into()),
            ]);
        });
    }
}

fn ask_curve(width: usize, height: usize, market: Auction, fill: Option<Sale>) -> Diagram {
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
            " YOUR BID ",
        );
        chart.dot(x, y, Selected, '◆');
    }
    chart
}

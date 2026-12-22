use super::*;
use crate::dealer::app::exit_basis;
use floor_engine::last_bid::{
    Bid,
    hypercore::{BANK, Block, DEPOSIT, Desk, HOUR, LOTS, Miss, Route, TARGET, Terms},
};

pub(super) fn setup_hint(terms: Terms, n: usize) -> String {
    match n {
        1 => format!(
            "After the deposit you have {} for bids.",
            usd(BANK - DEPOSIT)
        ),
        2 if terms.premium == Some(Money::ZERO) => {
            "The fast bridge is free. You can keep all your cash.".into()
        }
        2 => "Lease five to sell now while your new tokens travel.".into(),
        _ if terms.premium == Some(Money::ZERO) => "Choose 1 for cash only. Press Enter.".into(),
        _ => "Choose 2 to lease five. Press Enter.".into(),
    }
}

pub(super) fn auction_hint(desk: Desk, n: usize) -> String {
    if n == 3 {
        let (bid, route) = desk.suggested().expect("an open auction");
        return if bid == Bid::Pass {
            "Choose 1. Pass on this lot.".into()
        } else {
            format!("Bid {}. {}.", bid_name(bid), action(route))
        };
    }
    let lot = desk.lot().expect("an open auction");
    if let Some(short) = desk.shortfall(Bid::Low) {
        return if n == 1 {
            format!("You need {} more even at 95%.", usd(short))
        } else {
            "Pending sales cannot fund this purchase.".into()
        };
    }
    let i = desk.history().count();
    match (n, i) {
        (1, 0 | 2) => {
            let bid = if i == 0 { Bid::High } else { Bid::Low };
            format!(
                "{} costs {}. Elysium pays {}.",
                bid_name(bid),
                usd(lot.cost(bid)),
                usd(lot.local)
            )
        }
        (1, 1) => format!(
            "A slow sale pays at minute {}. The last bid is at {}.",
            lot.minute + HOUR,
            LOTS.last().unwrap().minute
        ),
        (1, _) => format!(
            "Elysium pays {}. Your rival wants {} profit.",
            usd(lot.local),
            usd(lot.hurdle)
        ),
        (_, 0) => "A quick sale frees cash for the next auction.".into(),
        (_, 1) => "Before you wait, check what you can still afford.".into(),
        (_, 2) => "An easy win can mean the lot costs too much.".into(),
        _ => "Your rival needs more profit, so a lower bid can win.".into(),
    }
}

fn premium(terms: Terms) -> String {
    terms
        .premium
        .map_or_else(|| "offline".into(), |fee| format!("+{} fee", usd(fee)))
}

// Short names are for the closing ledger and for disabled choices with a long reason.
fn name(route: Route) -> &'static str {
    match route {
        Route::Local => "Elysium",
        Route::Native => "Move",
        Route::Instant => "Fast",
        Route::Stock => "My five",
    }
}

fn action(route: Route) -> &'static str {
    match route {
        Route::Local => "Sell these on Elysium",
        Route::Native => "Move these to HyperCore, then sell",
        Route::Instant => "Use a fast bridge to HyperCore",
        Route::Stock => "Sell my five on HyperCore",
    }
}

fn action_label(route: Route, room: usize) -> &'static str {
    let full = action(route);
    if full.len() <= room {
        full
    } else {
        match route {
            Route::Local => "Sell on Elysium",
            Route::Native => "Move these to HyperCore",
            Route::Instant => "Use a fast bridge",
            Route::Stock => "Sell my five",
        }
    }
}

fn unavailable(panel: &mut Panel, route: Route, reason: String) {
    let room = panel.width.saturating_sub(4 + reason.chars().count());
    panel.disabled(action_label(route, room), reason);
}

fn route_reason(desk: &Desk, route: Route) -> Option<String> {
    Some(match desk.route_block(route)? {
        Block::Cash(short) => short_by(short),
        Block::Offline => "Bridge offline".into(),
        Block::NoStock => desk
            .pending()
            .find(|&(_, r)| r == Route::Stock)
            .map_or_else(
                || "No stock leased".into(),
                |(due, _)| format!("Refill at +{due}m"),
            ),
    })
}

impl Panel {
    pub(super) fn setup(&mut self, terms: Terms) -> String {
        self.rule("HYPERCORE   /   FOUR AUCTIONS");
        self.para(
            Bright,
            &format!(
                "Earn {} in total. Stock takes an hour to refill.",
                usd(TARGET)
            ),
        );
        self.blank();
        self.pair_panels(|left, right| {
            left.rule("YOUR STARTING CASH");
            left.choice(!terms.stocked, format!("1   Cash only           {}", usd(BANK)));
            left.choice(
                terms.stocked,
                format!("2   Lease five          {} cash", usd(BANK - DEPOSIT)),
            );
            left.para(
                Body,
                &format!("Deposit {} for five HyperCore tokens. Get it back after the last refill.", usd(DEPOSIT)),
            );
            left.blank();
            left.pair("[F] Fast bridge fee", Net, premium(terms));
            right.rule("AUCTIONS   /   FIVE wNVDAx EACH");
            right.line(Heading, "+0 min     +30 min     +60 min     +80 min");
            right.para(Body, &format!("{AUCTION} Your rival wins ties."));
            right.blank();
            right.para(Net, "Game time. Sample HyperCore and Elysium prices from a 2026 study. Transfers are simulated.");
        });
        "1/2 starting cash   F change bridge fee   Enter start auctions".into()
    }

    pub(super) fn dealer(&mut self, desk: Desk, bid: Bid, route: Route) -> String {
        let Some(lot) = desk.lot() else {
            return self.statement(desk);
        };
        let index = desk.history().count();
        self.pair(
            format!(
                "LOT {} / {}    +{} min    Simulated study",
                index + 1,
                LOTS.len(),
                lot.minute
            ),
            Bright,
            format!("Cash {}", usd(desk.cash())),
        );
        let basis = exit_basis(&desk, bid);
        let situation = if basis.is_none() {
            "Pass to advance the clock."
        } else if index + 1 == LOTS.len() {
            "A delayed sale carries price risk."
        } else {
            "Resell to fund the next auction."
        };
        self.line(Heading, situation);
        let mut pending = vec![];
        for (due, r) in desk.pending() {
            pending.push(format!(
                "{} +{due}m",
                if r == Route::Stock { "refill" } else { "sale" }
            ));
        }
        self.pair(
            if desk.stocked() {
                "Stock 5   /   Game time"
            } else {
                "Stock 0   /   Game time"
            },
            Net,
            if pending.is_empty() {
                "No transfers pending".into()
            } else {
                pending.join("   ")
            },
        );
        if let Some((prior, t)) = desk.history().last() {
            let result = match t.route {
                None if t.bid == Bid::Pass => "Passed".into(),
                None => "Outbid".into(),
                Some(r) => desk.realized(index - 1).map_or_else(
                    || "Sale pending".into(),
                    |profit| format!("{} {}", name(r), signed(profit)),
                ),
            };
            self.pair(
                format!("Rival {}% of reference", prior.rival()),
                Heading,
                result,
            );
        } else {
            self.line(Heading, "A higher price buys first. Your rival wins ties.");
        }
        self.pair_panels(|left, right| {
            left.rule(&format!(
                "WHEN TO BUY   /   {} REFERENCE",
                usd(lot.reference())
            ));
            for (i, b) in Bid::ALL.into_iter().enumerate() {
                let label = if i == 0 {
                    "1  Pass".into()
                } else {
                    format!(
                        "{}  {} of reference   Pay {}",
                        i + 1,
                        bid_name(b),
                        usd(lot.cost(b))
                    )
                };
                if let Some(n) = desk.shortfall(b) {
                    left.disabled(label, short_by(n));
                } else {
                    left.choice(bid == b, label);
                }
            }
            left.para(
                Body,
                &format!("Your rival wants {} profit on HyperCore.", usd(lot.hurdle)),
            );
            if let Some(next) = LOTS.get(index + 1) {
                left.line(
                    Net,
                    format!(
                        "Next lot costs {} at minute {}.",
                        usd(next.cost(Bid::High)),
                        next.minute
                    ),
                );
            }
            let Some(basis) = basis else {
                right.rule("HOW TO SELL   /   NOT ENOUGH CASH");
                let cash = format!("Need {} cash", usd(lot.cost(Bid::Low)));
                for r in Route::ALL {
                    let reason = match route_reason(&desk, r) {
                        Some(extra) => format!("{cash}, {extra}"),
                        None => format!("{cash} to buy"),
                    };
                    unavailable(right, r, reason);
                }
                return;
            };
            if bid == Bid::Pass {
                right.rule(&format!(
                    "HOW TO SELL   /   IF YOU PAY {}",
                    usd(lot.cost(basis))
                ));
            } else {
                right.rule("HOW TO SELL   /   IF YOU WIN");
            }
            // Leave room for the longest quote, including the stock refill time,
            // and two spaces between the action and the proceeds.
            let stock = format!("{} now, back +{}m", usd(lot.spot(basis)), lot.minute + HOUR);
            let width = right
                .width
                .saturating_sub(6 + stock.len())
                .min(action(Route::Native).len());
            for r in Route::ALL {
                if let Some(reason) = route_reason(&desk, r) {
                    unavailable(right, r, reason);
                    continue;
                }
                let label = action_label(r, width);
                let detail = match r {
                    Route::Local => format!("{} now", usd(lot.local)),
                    Route::Native => format!("Price set in {HOUR}m"),
                    Route::Instant => {
                        format!("{} after fee", usd(desk.sale_now(basis, r).unwrap()))
                    }
                    Route::Stock => stock.clone(),
                };
                right.choice(route == r, format!("{label:<width$}  {detail}"));
            }
        });
        self.gap();
        if basis.is_none() {
            self.line(
                Heading,
                "Pass only. You need the full price in cash before resale.",
            );
            return "Enter pass   R restart".into();
        }
        let (keys, prices) = if desk.shortfall(Bid::High).is_some() {
            ("1-2", "2")
        } else {
            ("1-3", "2 or 3")
        };
        let action = if bid == Bid::Pass {
            self.line(Dim, format!("Pass skips this lot. Pick {prices} to buy."));
            "pass"
        } else {
            let proceeds = desk.sale_now(bid, route).unwrap();
            self.para(
                Win,
                &format!(
                    "If you win, {} - {} + {} now = {}.",
                    usd(desk.cash()),
                    usd(lot.cost(bid)),
                    usd(proceeds),
                    usd(desk.cash_after_win(bid, route).unwrap())
                ),
            );
            "buy"
        };
        format!("{keys} price   ↑↓ how to sell   Enter {action}   R restart")
    }

    fn statement(&mut self, desk: Desk) -> String {
        let profit = desk.closing_profit().expect("all transfers settled");
        self.rule("YOUR RESULT   /   ALL TRANSFERS SETTLED");
        self.pair(
            "Stock deposit returned if leased",
            Bright,
            format!("Cash {}", usd(desk.cash())),
        );
        self.blank();
        self.line(
            Heading,
            format!(
                "{:<12}{:<6}{:<12}{:>8}{:>9}  {:>13}",
                "Price date", "Bid", "How you sold", "Paid", "Profit", "If sold later"
            ),
        );
        for (i, (lot, t)) in desk.history().enumerate() {
            let gain = desk.realized(i).expect("closed");
            let result = t
                .route
                .map_or(if t.bid == Bid::Pass { "-" } else { "Outbid" }, name);
            let paid = if t.route.is_some() {
                lot.cost(t.bid)
            } else {
                Money::ZERO
            };
            self.line(
                if gain < Money::ZERO { Alert } else { Body },
                format!(
                    "{}  {:<9}{:<6}{:<12}{:>8}{:>9}  {:>13}",
                    i + 1,
                    lot.date,
                    bid_name(t.bid),
                    result,
                    usd(paid),
                    signed(gain),
                    desk.native_profit_at_close(i)
                        .map_or_else(|| "-".into(), signed)
                ),
            );
        }
        self.para(
            Dim,
            "The last column shows profit after a one-hour transfer.",
        );
        let rivals = LOTS.map(|lot| format!("{}%", lot.rival())).join(", ");
        self.line(Net, format!("Rival bids in order   {rivals}"));
        if profit >= TARGET {
            self.total("TARGET MET", profit);
        } else {
            self.total(&format!("MISSED {} TARGET", usd(TARGET)), profit);
        }
        self.pair(
            "Simple strategy for comparison",
            Heading,
            signed(Desk::standing_profit()),
        );
        self.line(
            Dim,
            "Cash only. Bid 95% when you can and sell an hour later.",
        );
        self.blank();
        if let Some(miss) = desk.miss() {
            let advice = match miss {
                Miss::Loss { lot, amount } => {
                    format!("Lot {lot} lost {}. Pass on it next time.", usd(amount))
                }
                Miss::Opportunity {
                    lot,
                    missed,
                    extra,
                    bid,
                    route,
                } => {
                    let gain = if missed {
                        "could earn"
                    } else {
                        "could add another"
                    };
                    format!(
                        "Lot {lot} {gain} {} with cash ready. Bid {}. {}.",
                        usd(extra),
                        bid_name(bid),
                        action(route)
                    )
                }
            };
            self.para(Heading, &advice);
        }
        self.para(
            Body,
            "A cheaper bid can lose good lots. Waiting an hour also puts the sale price at risk.",
        );
        "R try new terms   Enter lender   M menu".into()
    }
}

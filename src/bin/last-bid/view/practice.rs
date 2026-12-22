use super::*;
use floor_engine::last_bid::practice::{Route, five};

impl Panel {
    pub(super) fn route(&mut self, r: Route) -> String {
        let q = r.quote(false);
        self.rule("WARM-UP   /   SELL ALL 20 TOKENS");
        self.para(Body,"Recorded Elysium pool quotes, 15 Dec 2026. A separate practice purchase outside a Floor loan.");
        self.para(
            Heading,
            &format!(
                "You paid 97% of a {} HyperCore bid = {}.",
                usd(q.benchmark),
                usd(q.cost)
            ),
        );
        self.para(Net, "Which route pays you more?");
        self.gap();
        self.pair_panels(|a, b| {
            a.rule("CHOOSE A ROUTE");
            a.choice(r == Route::ViaHype, "1   All 20 through the HYPE pool");
            a.choice(
                r == Route::Split,
                "2   Five direct, 15 through the HYPE pool",
            );
            b.rule("YOUR SALE");
            b.para(
                Body,
                &format!(
                    "{} direct + {} through HYPE = {}.",
                    usd(q.direct),
                    usd(q.via_hype),
                    usd(q.proceeds())
                ),
            );
            b.para(
                Heading,
                &format!("That means {} before network fees.", profit(q.gross())),
            );
        });
        "←→ or 1-2 choose   Enter confirm".into()
    }
    pub(super) fn extra(&mut self, r: Route, buy: bool) -> String {
        self.rule("WARM-UP   /   FIVE MORE?");
        self.para(Body,"You have not sold the first 20 yet. Larger sales get a lower price per token in the same pool.");
        self.para(
            Heading,
            "Buy five more only if selling them adds more than they cost.",
        );
        self.gap();
        self.pair_panels(|a, b| {
            a.rule("BEFORE THE SALE");
            a.choice(!buy, "1   Pass");
            a.choice(buy, format!("2   Buy five more for {}", usd(five().cost)));
            b.rule("RECORDED ELYSIUM QUOTES");
            b.pair("Sell 20", Net, usd(r.quote(false).proceeds()));
            b.pair("Sell 25", Net, usd(r.quote(true).proceeds()));
        });
        "←→ or 1-2 choose   Enter sell   R restart".into()
    }
    pub(super) fn ticket(&mut self, r: Route, buy: bool) -> String {
        let q = r.quote(buy);
        self.rule("WARM-UP   /   YOUR RESULT");
        self.para(
            Heading,
            &format!(
                "{} sale - {} paid means {} before network fees.",
                usd(q.proceeds()),
                usd(q.cost),
                profit(q.gross())
            ),
        );
        self.para(
            Body,
            &format!(
                "Five extra tokens add {} to the sale and cost {}.",
                usd(r.extra_sale()),
                usd(five().cost)
            ),
        );
        self.gap();
        self.para(
            Net,
            if r == Route::Split && !buy {
                "You found the best sale. Try the first fictional auction."
            } else {
                "Try splitting the sale and passing on the extra five."
            },
        );
        "Enter round 1   R retry   M menu".into()
    }
}

use super::*;
use floor_engine::last_bid::practice::{Route, SPOT_BID, five};

impl Panel {
    pub(super) fn route(&mut self, route: Route) -> String {
        let split = route == Route::Split;
        let q = route.quote(false);
        self.pair("FIVE MORE?   /   1 of 2", Net, "Recorded 15 Dec 2026");
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("FIND AN EXIT FOR 20 wNVDAx");
            a.gap();
            a.pair(
                format!("HyperCore bid · 20 at {SPOT_BID}"),
                Heading,
                usd(q.benchmark),
            );
            a.pair("You paid 97%", Bright, usd(q.cost));
            a.blank();
            a.choice(!split, "1   All 20 via HYPE");
            a.choice(split, "2   Split 5 direct / 15 via HYPE");
            b.rule("LOCAL QUOTES   /   ELYSIUM");
            b.gap();
            let direct = if split { 5 } else { 0 };
            for (name, n, value, ink) in [
                ("Direct", direct, q.direct, Heading),
                ("HYPE", 20 - direct, q.via_hype, Net),
            ] {
                let w = if b.width >= 60 { 29 } else { 20 };
                let dots = n * w / 20;
                b.rows.push(vec![
                    (Body, format!("{name:<6} {n:>2}  ")),
                    (ink, "█".repeat(dots)),
                    (Ghost, "░".repeat(w - dots)),
                    (
                        Heading,
                        format!(
                            "{:>size$}",
                            if n == 0 { "-".into() } else { usd(value) },
                            size = b.width - w - 11
                        ),
                    ),
                ]);
            }
            b.pair("Quoted proceeds", Heading, usd(q.proceeds()));
            b.blank();
            b.total("GROSS", q.gross());
        });
        self.blank();
        self.para(
            Dim,
            "Hypothetical purchase. Pool fees included. Gas and execution risk excluded.",
        );
        "←→ or 1-2 choose   Enter lock route".into()
    }

    pub(super) fn extra(&mut self, route: Route, buy: bool) -> String {
        let first = route.quote(false);
        let both = route.quote(true);
        self.pair("FIVE MORE?   /   2 of 2", Net, "Before the sale");
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("A SECOND LOT ARRIVES");
            a.gap();
            a.pair("Another 5 at 97%", Heading, usd(five().cost));
            a.pair("Resale of 5 alone", Heading, usd(five().proceeds()));
            a.total("FIVE ALONE", five().gross());
            a.blank();
            a.choice(!buy, "1   Pass on five");
            a.choice(buy, "2   Buy five more");
            b.rule("ONE SHARED HYPE ROUTE");
            b.gap();
            b.pair("HYPE leg now", Heading, usd(first.via_hype));
            b.pair("With five more", Bright, usd(both.via_hype));
            b.blank();
            b.para(
                Body,
                if route == Route::Split {
                    "Five still go direct. Compare the extra proceeds with the extra cost."
                } else {
                    "All 25 would go through the same pools. How much does that add?"
                },
            );
        });
        "←→ or 1-2 choose   Enter sell inventory   R restart".into()
    }

    pub(super) fn ticket(&mut self, route: Route, buy: bool) -> String {
        let a = route.quote(false);
        let b = route.quote(true);
        let q = route.quote(buy);
        self.pair(
            "PRACTICE   /   TRADE TICKET",
            Net,
            if buy {
                "Bought five more"
            } else {
                "Passed on five"
            },
        );
        self.blank();
        self.pair_panels(|left, right| {
            left.rule("YOUR TRADE");
            left.gap();
            left.pair("Tokens sold", Heading, q.tokens.to_string());
            left.pair("Paid", Body, usd(q.cost));
            left.pair("Sale quote", Heading, usd(q.proceeds()));
            left.total("GROSS", q.gross());
            right.rule("WHAT CHANGED?");
            right.gap();
            right.pair("Extra proceeds", Heading, usd(b.proceeds() - a.proceeds()));
            right.pair("Extra cost", Body, usd(b.cost - a.cost));
            right.total("ADDING FIVE", b.gross() - a.gross());
            right.blank();
            right.pair(
                "20 via HYPE",
                Body,
                signed(Route::ViaHype.quote(false).gross()),
            );
            right.pair("20 split", Win, signed(Route::Split.quote(false).gross()));
        });
        self.blank();
        self.para(
            Body,
            "Two lots share the same pool depth. Practice stays separate from your scored shifts.",
        );
        "Enter play LB-01    R retry practice    M menu".into()
    }
}

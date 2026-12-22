use super::*;
use floor_engine::last_bid::{BRIDGE_MINUTES, C_BID_MINUTE, hypercore::TARGET};

const DISABLED_CHOICES: &str =
    "Arrows skip choices marked ×. If only Pass is available, press Enter.";

pub(super) fn hint(app: &App) -> String {
    use floor_engine::last_bid::{
        Bid,
        practice::{Route, five},
    };
    let duel = !matches!(app.turn, Turn::Solo);
    let n = app.hints;
    match app.page {
        Page::Setup(terms) => hypercore::setup_hint(terms, n),
        Page::Dealer(desk, ..) => hypercore::auction_hint(desk, n),
        Page::Route(_) => {
            let q = Route::ViaHype.quote(false);
            match n {
                1 => format!(
                    "One pool pays {} for 20. You paid {}.",
                    usd(q.proceeds()),
                    usd(q.cost)
                ),
                2 => "Each extra token gets less. Send some elsewhere.".into(),
                _ => format!(
                    "Choose 2. You end {} ahead.",
                    usd(Route::suggested().quote(false).gross())
                ),
            }
        }
        Page::Extra(r, _) => match n {
            1 => "Compare selling 25 with selling the first 20.".into(),
            2 => format!(
                "Five more add {} and cost {}.",
                usd(r.extra_sale()),
                usd(five().cost)
            ),
            _ => if r.buy_extra() {
                "Buy five."
            } else {
                "Choose Pass."
            }
            .into(),
        },
        Page::Bids { .. } => {
            let s = app.shift;
            let code = app.code;
            let [one, two] = s.local_forecast(code);
            match n {
                1 => format!("Selling five pays {} here. Ten pay {}.", usd(one), usd(two)),
                2 => format!(
                    "The second lot adds {}. A higher bid costs {}.",
                    usd(two - one),
                    usd(s.cost_at_reference(code, Bid::High))
                ),
                _ => desk::bid_plan(s.suggest_bids(code, duel)),
            }
        }
        Page::Inventory(f, _) => {
            let (e, _) = f.best_sale(duel);
            if f.tokens() == 0 {
                return "No tokens. Press Enter to reach lot C.".into();
            }
            let p = f.route(e).unwrap();
            match n {
                1 => format!(
                    "The worse ending counts. The bridge could pay {}.",
                    usd(f
                        .route(Exit::Bridge)
                        .unwrap()
                        .delivery()
                        .unwrap()
                        .iter()
                        .map(|d| d.sale)
                        .min()
                        .unwrap())
                ),
                2 => format!("{} leaves {} for C.", exit_name(e), usd(p.free())),
                _ => format!(
                    "Choose {}. {}.",
                    Exit::ALL.iter().position(|&x| x == e).unwrap() + 1,
                    exit_name(e)
                ),
            }
        }
        Page::Late(p, _) => {
            let l = p.late();
            match n {
                1 => format!("C costs {} and sells for {}.", usd(l.ask), usd(l.resale)),
                2 => format!(
                    "You have {}. The lot brings {}.",
                    usd(p.free()),
                    profit(l.spread())
                ),
                _ => if p.buy_next() {
                    "Choose 2. Buy C."
                } else {
                    "Choose 1. Pass."
                }
                .into(),
            }
        }
        _ => unreachable!(),
    }
}

impl Panel {
    pub(super) fn dialog(&mut self, app: &App, overlay: Overlay) -> String {
        match overlay {
            Overlay::PassBoth => {
                self.center(Selected, " PASS ON BOTH LOTS? ");
                self.blank();
                self.center(Body, "You will have no inventory for the bridge.");
                return "Y pass both    Esc edit prices".into();
            }
            Overlay::Abandon => {
                self.center(Selected, " ABANDON DUEL? ");
                self.blank();
                self.center(Body, "Both players will lose this round.");
                return "Y abandon duel    Esc keep playing".into();
            }
            Overlay::Quit => {
                self.center(Selected, " LEAVE THE ARCADE? ");
                self.blank();
                self.center(Body, "Unfinished rounds will be lost.");
                return "Y or Enter quit    N or Esc stay".into();
            }
            Overlay::Card => {
                self.rule("PRINTED TO TERMINAL   /   SIM");
                self.blank();
                for line in app.card().lines() {
                    self.para(Win, line);
                }
            }
            Overlay::Bill => {
                self.dealer_bill(app.inspected().expect("a completed round"));
                if app.first().is_some() {
                    return format!(
                        "Player {}  Tab swap   L lender receipt   Enter return",
                        if app.inspect_first { 1 } else { 2 }
                    );
                }
                return "L lender receipt   Enter or Esc return".into();
            }
            Overlay::Vault => {
                self.vault(
                    app.inspected()
                        .expect("only completed rounds have receipts"),
                );
                if app.first().is_some() {
                    return format!(
                        "Player {}  Tab swap   Enter return to dealer",
                        if app.inspect_first { 1 } else { 2 }
                    );
                }
                return "Enter or Esc return to dealer".into();
            }
            Overlay::Help if app.page.practice() => {
                self.rule("FIVE MORE?   /   PRACTICE");
                self.scenario(PRACTICE);
                self.para(Heading, "You bought 20 wNVDAx at 97% of a HyperCore spot bid. Choose how to sell them for USDC on Elysium.");
                self.blank();
                self.para(
                    Body,
                    "Route all 20 through HYPE, or sell five directly and route the other 15 \
                    through HYPE. Any extra tokens share those pools. Larger sales get a \
                    lower price per token.",
                );
                self.blank();
                self.para(Net, &format!("{PRACTICE_SOURCE} Pool fees are included. Network fees and execution risk are excluded."));
            }
            Overlay::Help if matches!(app.page, Page::Setup(_) | Page::Dealer(..)) => {
                self.rule("HYPERCORE   /   DEALER PRACTICE");
                self.para(Heading, &format!("Earn {} over four lots. Buy all five tokens after a default. Pay before resale, even with the fast bridge. {DISABLED_CHOICES} Passing or losing a bid costs nothing.", usd(TARGET)));
                self.para(Body, "Choose cash or leased stock. F changes the bridge fee. H gives three hints here and at each auction.");
                self.blank();
                self.para(Body,"The rival accepts at the highest whole percent that leaves its minimum profit at the current HyperCore quote. It wins ties. A cheap win can mean everyone else saw a loss.");
                self.blank();
                self.para(Body,"Sell on Elysium now, or move to HyperCore to sell in 60 game minutes. A fast bridge sells now for a fee. You can sell five tokens you hold on HyperCore now and refill in 60 game minutes.");
                self.blank();
                self.para(Net,"Payments due at an auction arrive first. The game makes sale proceeds spendable immediately. A real HyperCore sale and the return of USDC to Elysium are separate steps. No live bridge or precompile.");
                self.para(
                    Net,
                    "This rush remixes four cases. Rivals and timing are fictional.",
                );
            }
            Overlay::Help => {
                self.rule("LAST BID   /   FIELD GUIDE");
                self.round_steps();
                self.blank();
                self.para(
                    Heading,
                    &format!(
                        "You are the dealer. You buy the collateral of defaulted loans. {AUCTION} \
                    A price drop alone cannot trigger a sale on Floor."
                    ),
                );
                self.blank();
                self.para(
                    Body,
                    "Pick when to buy A and B. Set 95% or 97% of the settlement \
                    price, capped at $125, or pass. Each bid sets cash aside and costs $1, \
                    even if a rival wins.",
                );
                self.para(Net, DISABLED_CHOICES);
                self.para(Body, "Markets 0001-9999 show local sales for five and ten, the lower delivery on five \
                    with or without a price lock, and C's price and profit. Rivals win ties.");
                self.para(
                    Body,
                    "For those markets, use $120 as the reference. Settlement is $120 to $123. Each $1 increase adds \
                    $5 per lot to early sales and raises your purchase cost by the promised share.",
                );
                self.blank();
                self.para(
                    Body,
                    &format!(
                        "When A and B default, sell locally or bridge five and sell the rest now. \
                        In later rounds you can bet on a fall to cancel out a price change. Decide on C at +{C_BID_MINUTE}m. \
                        The game releases sale proceeds and the {} deposit at +{BRIDGE_MINUTES}m.", usd(MARGIN)
                    ),
                );
                self.blank();
                self.para(
                    Body,
                    "C's Dutch auction was already running when A and B defaulted. Its put \
                    was still pending more than 24h past expiry, so the put strike sets the \
                    reference. The put belongs to the loan.",
                );
                self.blank();
                self.para(
                    Heading,
                    "D starts a local duel. \
                    Take turns privately. Higher score wins. Both receipts appear after \
                    player two finishes.",
                );
                self.blank();
                self.para(Body, "A + marks 80% of the profit goal. A star clears it. N changes markets at the menu or after a result. 0 restores the original rounds at the menu.");
                self.para(
                    Net,
                    "Arrows and numbers select. Enter confirms. H gives hints.",
                );
                self.para(
                    Net,
                    "V opens your bill. L then shows the lender's receipt. Q quits.",
                );
                self.blank();
                self.rule("SOURCES");
                self.para(Body, "The three rounds use fictional prices and fills.");
                self.para(Net, &format!("Warm-up uses wNVDAx. {PRACTICE_SOURCE}"));
                self.para(Net, "Four auctions on HyperCore uses modeled historical sales and simulated transfers.");
            }
        }
        "Enter or Esc return".into()
    }
}

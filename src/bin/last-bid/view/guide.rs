use super::*;

fn hints(page: Page) -> [&'static str; 3] {
    match page {
        Page::Route(..) => [
            "Both routes start with the same purchase.",
            "A shallow pool pays less for the last tokens.",
            "Watch the gross result as you change the number sent through HYPE.",
        ],
        Page::Extra(..) => [
            "The first lot has not sold yet.",
            "Five on their own would get the whole pool to themselves.",
            "Subtract the old HYPE quote from the new one. Can that difference pay for five?",
        ],
        Page::Bids { .. } => [
            "The highest bidder owns the lot, even if it is hard to sell.",
            "Each promise uses its own cash and costs a fee. The rivals have different budgets.",
            "Compare the rival ranges. Can you win the lots you want without paying extra?",
        ],
        Page::Inventory(..) => [
            "Add today's local proceeds to just one of the two delivery amounts.",
            "The weaker ending sets your score. A short changes both endings.",
            "Check free cash for C. A profitable delivery can still arrive too late.",
        ],
        Page::Late(..) => [
            "You can only spend the cash available now.",
            "Only the loan gets the put, even if you buy the tokens.",
            "Compare the resale spread to zero. A loss here reduces both endings.",
        ],
        _ => unreachable!("only decisions offer hints"),
    }
}

impl Panel {
    pub(super) fn dialog(&mut self, app: &App, overlay: Overlay) -> String {
        match overlay {
            Overlay::Quit => {
                self.center(Selected, " LEAVE LAST BID? ");
                self.blank();
                self.center(Body, "Unfinished shifts will be lost.");
                return "Y or Enter quit    N or Esc stay".into();
            }
            Overlay::Card => {
                self.rule("PRINTED TO TERMINAL   /   SIM");
                self.blank();
                for line in app.card().lines() {
                    self.line(Win, line);
                }
            }
            Overlay::Hint => {
                self.rule("DESK NOTES");
                for hint in hints(app.page).iter().take(app.hints) {
                    self.blank();
                    self.para(Heading, hint);
                }
                if app.hints < 3 {
                    return "H another hint    Enter return".into();
                }
            }
            Overlay::Vault => {
                self.vault(
                    app.inspected()
                        .expect("only completed shifts have receipts"),
                );
                if app.first().is_some() {
                    return format!(
                        "Player {}    Tab switch player    Enter return",
                        if app.inspect_first { 1 } else { 2 }
                    );
                }
            }
            Overlay::Help => {
                self.rule("LAST BID   /   FIELD GUIDE");
                self.blank();
                self.para(
                    Heading,
                    "Practice uses recorded pool quotes and a hypothetical purchase. The \
                    three scored shifts use fictional prices and fills.",
                );
                self.blank();
                self.para(
                    Body,
                    "A and B use a game rule. Promise 95% or 97% of a future settlement \
                    price up to $125, or pass. Each promise reserves cash and costs $1, \
                    even if a rival wins.",
                );
                self.blank();
                self.para(
                    Body,
                    "Win five or ten tokens. Sell together, or bridge five and sell the rest \
                    now. An optional short opens only after purchase. Its $100 margin \
                    returns with delivery.",
                );
                self.blank();
                self.para(
                    Body,
                    "C is an older loan in a Dutch auction. Its put is still pending more \
                    than 24h past expiry, so the strike sets the reference. The put belongs \
                    to the loan.",
                );
                self.blank();
                self.para(
                    Heading,
                    "Your lower profit across two endings counts. D starts a local duel. \
                    Take turns privately. Higher score wins. Both receipts appear after \
                    player two finishes.",
                );
                self.blank();
                self.para(
                    Net,
                    "Arrows and numbers select. Enter confirms. H gives hints. V inspects \
                    recovery at the end. Q quits.",
                );
            }
        }
        "Enter or Esc return".into()
    }
}

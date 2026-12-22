use super::*;
use floor_engine::last_bid::{
    BRIDGE_MINUTES, Bid, C_BID_MINUTE, FEE, HEDGE_COST, Improvement, LOT,
};
use std::cmp::Ordering;

pub(super) fn bid_plan(bids: [Bid; 2]) -> String {
    let instruction = |bid, lot| {
        if bid == Bid::Pass {
            format!("Pass on {lot}.")
        } else {
            format!("Bid {} on {lot}.", bid_name(bid))
        }
    };
    format!(
        "{} {}",
        instruction(bids[0], 'A'),
        instruction(bids[1], 'B')
    )
}

impl Panel {
    pub(super) fn round_steps(&mut self) {
        self.line(Heading, "1. Bid on two lots.");
        self.line(Heading, "2. Sell what you win.");
        self.line(Heading, "3. Buy a third lot if you have cash left.");
        self.para(
            Net,
            "Then the price falls or rises. Your score is the lower profit.",
        );
    }

    pub(super) fn bids(&mut self, app: &App, active: usize, bids: [Bid; 2]) -> String {
        let s = app.shift;
        let code = app.code;
        let base = s.reference(code);
        self.pair(
            if code == 0 {
                format!("BID   /   {}", s.title())
            } else {
                format!("BID   /   {}   #{code:04}", s.title())
            },
            Win,
            format!("Earn {} in both endings", usd(s.target())),
        );
        if s == Shift::Double && code == 0 && matches!(app.turn, Turn::Solo) {
            self.round_steps();
        }
        self.gap();
        self.para(Body,&format!("Five tokens per lot. Each bid costs {}, even if you lose. A higher bid buys first. Your rival wins ties.", usd(FEE)));
        self.line(
            Net,
            format!("Reference ${base} per token. Cash {}.", usd(CASH)),
        );
        self.pair_panels(|a, b| {
            a.rule("YOUR TWO LOTS   /   RIVAL BID RANGES");
            for (i, bid) in bids.into_iter().enumerate() {
                let label = ["A", "B"][i];
                let rival = s.indications(code)[i];
                a.choice(
                    active == i,
                    format!(
                        "{label}  {rival} of reference   {}",
                        if bid == Bid::Pass {
                            "Pass".into()
                        } else {
                            format!("Bid {}", usd(s.cost_at_reference(code, bid)))
                        }
                    ),
                );
            }
            let held = Bid::reserved_for(bids);
            if held > Money::ZERO {
                a.line(
                    Net,
                    format!("   Set aside {} until the auctions finish.", usd(held)),
                );
            }
            b.rule("PICK A PRICE FOR THE SELECTED LOT");
            for (i, bid) in Bid::ALL.into_iter().enumerate() {
                let payment = if code == 0 { "Pay" } else { "Example" };
                let label = if i == 0 {
                    "1  Pass".into()
                } else {
                    format!(
                        "{}  {}   {payment} {} if you win",
                        i + 1,
                        bid_name(bid),
                        usd(s.cost_at_reference(code, bid))
                    )
                };
                if let Some(n) = bid.shortfall_with(bids[1 - active]) {
                    b.disabled(format!("{}  {}", i + 1, bid_name(bid)), short_by(n))
                } else {
                    b.choice(bids[active] == bid, label)
                }
            }
        });
        if code != 0 {
            self.para(Net, &s.outlook(code))
        } else {
            self.line(Net, "Cash set aside includes room for a price increase.")
        }
        "↑↓ lot   ←→ price   Enter confirm both".into()
    }

    pub(super) fn inventory(&mut self, app: &App, f: Fills, exit: Exit) -> String {
        self.pair(
            "SELL   /   ELYSIUM",
            Bright,
            format!("You bought {} tokens for {}.", f.tokens(), usd(f.paid())),
        );
        let routes = app.shift.routes(app.code, !matches!(app.turn, Turn::Solo));
        if f.tokens() == 0 {
            self.para(
                Heading,
                "You have no tokens to sell. You can still bid on C.",
            );
            for &e in routes {
                self.disabled(exit_name(e), "No tokens")
            }
            return "Enter continue to lot C".into();
        }
        self.para(Body,&format!("The bridge moves five tokens in {BRIDGE_MINUTES} minutes. Sell any others here now. Lot C arrives in {C_BID_MINUTE} minutes."));
        self.gap();
        self.pair_panels(|a, b| {
            a.rule("HOW TO SELL");
            for (i, &e) in routes.iter().enumerate() {
                if let Some(p) = f.route(e) {
                    a.choice(e == exit, format!("{}   {}",i+1,exit_name(e)));
                    if let Some([fall,rise]) = p.delivery() {
                        a.line(Net,format!("     Later {} or {}",usd(fall.net()),usd(rise.net())));
                    } else {
                        a.line(Net,format!("     Now {}",usd(p.local())))
                    }
                } else {
                    a.disabled(exit_name(e),format!("Need {} deposit", usd(MARGIN)))
                }
            }
            let p = f.route(exit).unwrap();
            b.rule("CASH FOR LOT C");
            let deposit = if p.deposit()>Money::ZERO { format!(" - {} deposit", usd(p.deposit())) } else { String::new() };
            b.para(Heading,&format!("{} left + {} sale{deposit} = {} for C.",usd(f.cash_left()),usd(p.local()),usd(p.free())));
            b.line(Net,format!("C costs {}. Bid fees come out at close.",usd(p.late().ask)));
            if routes.contains(&Exit::Hedged) {
                b.para(Body,&format!("A price lock bets on a fall to cancel out a price change. It costs {}. A {} deposit returns on delivery.", usd(HEDGE_COST), usd(MARGIN)))
            }
        });
        self.para(Net, "Your lower profit across both endings counts.");
        format!("↑↓ or 1-{} choose   Enter sell", routes.len())
    }

    pub(super) fn late(&mut self, p: Position, buy: bool) -> String {
        let l = p.late();
        self.rule("LOT C   /   BUY THE LAST FIVE?");
        self.para(
            Heading,
            &format!(
                "{} cash available. You can sell immediately on Elysium.",
                usd(p.free())
            ),
        );
        self.gap();
        self.line(
            Body,
            format!(
                "{} sale - {} cost means {}.",
                usd(l.resale),
                usd(l.ask),
                profit(l.spread())
            ),
        );
        self.gap();
        self.choice(!buy, "1   Pass");
        if let Some(n) = l.shortfall(p.free()) {
            self.disabled("2   Buy C", short_by(n));
            self.para(Net, "The bridge pays too late for this auction.");
            "Enter pass and finish".into()
        } else {
            self.choice(buy, "2   Buy C and sell here");
            "←→ or 1-2 choose   Enter finish".into()
        }
    }
    pub(super) fn receipt(&mut self, app: &App, last: Receipt) -> String {
        let receipt = app.inspected().expect("a completed shift");
        let p = receipt.position;
        let fills = p.fills();
        let duel = app.first().is_some();
        if let Some(first) = app.first() {
            let winner = match first.score().cmp(&last.score()) {
                Ordering::Less => "PLAYER 2 WINS",
                Ordering::Equal => "TIE GAME",
                Ordering::Greater => "PLAYER 1 WINS",
            };
            self.pair(
                winner,
                Win,
                format!("P1 {}   P2 {}", signed(first.score()), signed(last.score())),
            );
            self.line(
                Net,
                if app.inspect_first {
                    "Showing player 1"
                } else {
                    "Showing player 2"
                },
            );
        } else {
            let result = if receipt.cleared() {
                if app.lights.lit > 0 {
                    "* ROUND CLEARED!"
                } else {
                    "· ROUND CLEARED!"
                }
            } else {
                if app.shift.near_miss(receipt.score()) {
                    "+ NEAR MISS"
                } else {
                    "TARGET MISSED"
                }
            };
            self.pair(
                format!("{result}   {}", app.lights.banner),
                Heading,
                format!("Goal {} in both endings", usd(app.shift.target())),
            );
        }
        self.blank();
        self.rule("LOWER PROFIT COUNTS");
        self.pair("Bought", Body, usd(receipt.purchases()));
        self.pair(
            if p.exit() == Exit::Hedged {
                "Sold, including the price lock"
            } else {
                "Sold"
            },
            Body,
            usd(receipt.sales()),
        );
        self.para(
            Heading,
            &format!(
                "{} sold - {} bought - {} fees means {}.",
                usd(receipt.sales()),
                usd(receipt.purchases()),
                usd(fills.fees()),
                profit(receipt.score())
            ),
        );
        self.gap();
        if p.delivery().is_some() {
            self.para(
                Net,
                &format!(
                    "Price falls or rises. The two results are {} and {}.",
                    signed(receipt.profit[0]),
                    signed(receipt.profit[1])
                ),
            );
        }
        if !duel && let Some(improvement) = receipt.improvement(false) {
            let advice = match improvement {
                Improvement::BuyC(extra) => format!("Lot C would have added {}.", usd(extra)),
                Improvement::PassC(loss) => {
                    format!("Lot C lost you {}. Pass on it next time.", usd(loss))
                }
                Improvement::Sale { exit, buy_c, extra } => format!(
                    "{}. Then {} C. That adds {} to your lower result.",
                    exit_name(exit),
                    if buy_c { "buy" } else { "pass on" },
                    usd(extra)
                ),
                Improvement::Bids(bids) => format!("Change your opening bids. {}", bid_plan(bids)),
            };
            self.para(Net, &advice);
        }
        if duel {
            "Tab swap  V bill  C card  R rematch  N new market  Enter menu".into()
        } else {
            let next = if !receipt.cleared() {
                "retry"
            } else if app.shift.number() == SHIFTS.len() {
                "HyperCore"
            } else {
                "next"
            };
            format!("Enter {next}  R replay  V bill  D duel  C card  N new market")
        }
    }

    pub(super) fn dealer_bill(&mut self, r: Receipt) {
        let p = r.position;
        let fills = p.fills();
        self.rule("YOUR BILL   /   DEALER");
        for (lot, award) in ['A', 'B'].into_iter().zip(fills.lots()) {
            let detail = if award.ours {
                format!("bought {}", usd(award.price))
            } else if award.bid == Bid::Pass {
                "passed".into()
            } else {
                format!(
                    "outbid at {}. Rival bid {}%.",
                    bid_name(award.bid),
                    award.rival
                )
            };
            self.line(Body, format!("{lot}   {detail}"));
        }
        if let Some([first, extra]) = p.local_split() {
            self.para(
                Net,
                &format!(
                    "Sold ten together here. First five {} + next five {} = {}.",
                    usd(first),
                    usd(extra),
                    usd(p.local())
                ),
            );
        } else if p.local() > Money::ZERO {
            self.line(Net, format!("    Sold five here for {}.", usd(p.local())));
        }
        if let Some(deliveries) = p.delivery() {
            self.line(
                Net,
                "    Sold five by bridge. The price could fall or rise.",
            );
            if p.exit() == Exit::Hedged {
                self.line(
                    Net,
                    format!("    Price lock includes the {} cost.", usd(HEDGE_COST)),
                );
            }
            for (ending, d) in ["fell", "rose"].into_iter().zip(deliveries) {
                let mut detail = format!("{} (price {ending})", usd(d.sale));
                if p.exit() == Exit::Hedged {
                    detail.push_str(&format!(
                        ". Price lock {} = {}.",
                        signed(d.hedge),
                        usd(d.net())
                    ));
                }
                self.line(Net, format!("      {detail}"));
            }
        }
        let c = p.late();
        match r.recovery {
            LateRecovery::Listed => self.line(Body, "C   passed"),
            LateRecovery::Sold { .. } => self.line(
                Body,
                format!("C   bought {}, sold {}", usd(c.ask), usd(c.resale)),
            ),
        }
        self.gap();
        self.pair("Bid fees", Body, usd(fills.fees()));
        self.pair("Bought", Body, usd(r.purchases()));
        let sales = r
            .sale_parts()
            .into_iter()
            .filter(|&v| v != Money::ZERO)
            .map(usd)
            .collect::<Vec<_>>();
        if sales.len() > 1 {
            self.para(
                Body,
                &format!("Sold  {} = {}", sales.join(" + "), usd(r.sales())),
            );
        } else {
            self.pair("Sold", Body, usd(r.sales()));
        }
        self.rule("LOWER RESULT");
        self.para(
            Heading,
            &format!(
                "{} - {} - {} = {}.",
                usd(r.sales()),
                usd(r.purchases()),
                usd(fills.fees()),
                profit(r.score())
            ),
        );
    }

    pub(super) fn vault(&mut self, r: Receipt) {
        let fills = r.position.fills();
        self.line(
            Player(PlayerRole::Lender),
            "Now switch sides. You are the lender.",
        );
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("A + B   /   ELYSIUM SAMPLE   /   SETTLED");
            a.pair("Due per loan", Heading, usd(fills.loan().due()));
            for (i, award) in fills.lots().into_iter().enumerate() {
                let rec = award.recovery;
                a.pair(
                    format!("{}   Sale + put", ["A", "B"][i]),
                    Bright,
                    format!("{} + {}", usd(award.price), usd(fills.put())),
                );
                a.pair("    Lending vault receives", Body, usd(rec.vault));
                let miss = rec.principal_loss + rec.missed_interest;
                if miss > Money::ZERO {
                    a.pair("    Shortfall incl. interest", Alert, usd(miss));
                } else {
                    a.pair("    Borrower surplus", Net, usd(rec.surplus));
                }
            }
            b.rule("C   /   PUT AFTER SALE WINDOW");
            b.pair("Due", Heading, usd(r.position.late().loan.due()));
            match r.recovery {
                LateRecovery::Listed => {
                    b.pair("Still listed · put held", Bright, usd(r.put));
                    b.para(
                        Body,
                        "No sale, no distribution. The loan is still due. \
                        No loss has been realized.",
                    );
                }
                LateRecovery::Sold { at_sale, after } => {
                    b.pair("At resolution", Body, usd(at_sale.vault));
                    b.pair("Late put", Heading, usd(r.put));
                    b.pair(
                        "    Lending vault top-up",
                        Bright,
                        usd(after.vault - at_sale.vault),
                    );
                    b.pair("    Borrower surplus", Net, usd(after.surplus));
                    b.pair("Lending vault total", Bright, usd(after.vault));
                }
            }
        });
        if let Some([down, up]) = r.position.delivery()
            && r.position.exit() == Exit::Hedged
        {
            self.gap();
            self.para(
                Dim,
                &format!(
                    "Price lock · {LOT} at ${} · ends at ${} or ${} · cost {}",
                    fills.settlement(),
                    down.short_close,
                    up.short_close,
                    usd(HEDGE_COST)
                ),
            );
        }
    }
}

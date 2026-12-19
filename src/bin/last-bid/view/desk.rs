use super::*;
use floor_engine::last_bid::{Bid, CAP, FEE, HEDGE_COST, LOT};
use std::cmp::Ordering;

impl Panel {
    pub(super) fn reserve(&mut self, shift: Shift, active: usize, bids: [Bid; 2]) -> String {
        let reserved = bids[0].reserve() + bids[1].reserve();
        self.pair(
            format!("1/3   {}", shift.title()),
            Win,
            format!("Both endings at least {}", shift.target()),
        );
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("PROMISE A SHARE OF SETTLEMENT");
            a.gap();
            a.line(Body, "Two lots of five. Higher bid takes the whole lot.");
            a.blank();
            a.line(Dim, "   Lot   Rival range      Your bid   Reserve");
            for (i, bid) in bids.into_iter().enumerate() {
                let label = ["A", "B"][i];
                let range = shift.indications(0)[i];
                let reserve = usd(bid.reserve());
                a.choice(
                    active == i,
                    format!(
                        "{label}     {range:<14}  {:>6}    {reserve:>8}",
                        bid_name(bid)
                    ),
                );
            }
            a.gap();
            a.line(Net, "   [1] Pass       [2] 95%       [3] 97%");
            b.rule("CASH   /   BEFORE DEFAULT");
            b.gap();
            b.pair(
                "Reserved",
                Heading,
                format!("{} of {}", usd(reserved), usd(CASH)),
            );
            let bars = |value: Money| {
                ((value.micros() * b.width as i64 + CASH.micros() / 2) / CASH.micros()) as usize
            };
            let n = bars(bids[0].reserve());
            let total = bars(reserved).min(b.width);
            b.rows.push(vec![
                (Bright, "█".repeat(n)),
                (Net, "▓".repeat(total - n)),
                (Ghost, "░".repeat(b.width - total)),
            ]);
            if reserved > CASH {
                b.pair(
                    "Lower a bid",
                    Alert,
                    format!("Short by {}", usd(reserved - CASH)),
                );
            } else {
                b.pair("Free after reserves", Bright, usd(CASH - reserved));
            }
            b.gap();
            b.para(
                Body,
                &format!(
                    "Reference cap ${CAP} per token. Each promise costs {FEE} at close, \
                    even if a rival wins."
                ),
            );
        });
        self.blank();
        self.para(Heading, &shift.outlook(0));
        "↑↓ lot   ←→ or 1-3 bid   Enter lock both".into()
    }

    pub(super) fn inventory(&mut self, fills: Fills, exit: Exit) -> String {
        self.pair(
            "2/3   SIMULTANEOUS DEFAULTS",
            Bright,
            format!("You won {} tokens", fills.tokens()),
        );
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("BOTH PUTS SETTLED");
            a.gap();
            a.pair(
                format!("${} strike", fills.loan().strike),
                Heading,
                format!("${} settlement", fills.settlement()),
            );
            for (i, award) in fills.lots().into_iter().enumerate() {
                let label = ["A", "B"][i];
                let (ink, buyer) = if award.ours {
                    (Bright, "Desk")
                } else {
                    (Body, "Rival")
                };
                a.pair(
                    format!(
                        "{label}   You {:<4}   Rival {}%",
                        bid_name(award.bid),
                        award.rival
                    ),
                    ink,
                    format!("{buyer} pays {}", usd(award.price)),
                );
            }
            a.pair("Cash after purchases", Bright, usd(CASH - fills.paid()));
            a.pair("Fees due at close", Body, usd(fills.fees()));
            if fills.tokens() == 0 {
                b.rule("NO INVENTORY");
                b.blank();
                b.para(
                    Body,
                    "Both rivals paid. Your reserves are free again. \
                    You can still bid on the late lot.",
                );
                return;
            }
            a.gap();
            a.para(
                Dim,
                &format!(
                    "Bridge up to five for 24h. Sell any excess locally first. \
                    A short locks {MARGIN} until delivery."
                ),
            );
            b.rule("NET RESALE   /   USDC");
            b.gap();
            b.line(Dim, "   Route               Now  Drop +24h  Rise +24h");
            for (i, choice) in Exit::ALL.into_iter().enumerate() {
                let Some(p) = fills.route(choice) else {
                    continue;
                };
                let [down, up] = p
                    .delivery()
                    .map(|d| d.map(|v| usd(v.net())))
                    .unwrap_or(["-".into(), "-".into()]);
                b.choice(
                    choice == exit,
                    format!(
                        "{} {:<14} {:>7} {down:>10} {up:>9}",
                        i + 1,
                        exit_name(choice),
                        usd(p.local())
                    ),
                );
            }
            b.gap();
            if let Some(p) = fills.route(exit) {
                b.pair("Free for the next lot", Bright, usd(p.free()));
                if let Some(pair) = p.delivery()
                    && exit == Exit::Hedged
                {
                    b.pair(
                        "Short included above",
                        Net,
                        format!("{} / {}", signed(pair[0].hedge), signed(pair[1].hedge)),
                    );
                } else if fills.tokens() == 2 * LOT {
                    b.line(Net, "Selling ten consumes more of the same pools.");
                } else {
                    b.line(Net, "Only the lower ending counts.");
                }
            }
        });
        if fills.tokens() == 0 {
            "Enter continue to lot C".into()
        } else {
            "↑↓ or 1-3 choose exit   Enter execute".into()
        }
    }

    pub(super) fn late(&mut self, p: Position, buy: bool) -> String {
        let lot = p.late();
        self.pair("3/3   THE PUT IS LATE", Net, "Whole lot · 5 tokens");
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("LOT C   /   DUTCH AUCTION");
            a.gap();
            a.pair(
                "Expiry +25h   strike as reference",
                Heading,
                format!("${} ref", lot.loan.strike),
            );
            a.pair("72 min later   ask at 94%", Bright, usd(lot.ask));
            a.pair("Fresh local exit after costs", Heading, usd(lot.resale));
            a.total("RESALE SPREAD", lot.spread());
            a.gap();
            a.para(
                Dim,
                "No standing promise covers C. Only the loan gets the late put.",
            );
            b.rule("CAN YOU PAY NOW?");
            b.gap();
            b.pair(
                "On bridge",
                Body,
                if p.exit() == Exit::Local {
                    "No tokens"
                } else {
                    "5 tokens"
                },
            );
            b.pair(
                "Margin held",
                Body,
                usd(if p.exit() == Exit::Hedged {
                    MARGIN
                } else {
                    Money::ZERO
                }),
            );
            b.pair("Available now", Bright, usd(p.free()));
            b.choice(!buy, "1   Pass");
            b.choice(buy, "2   Buy and resell");
            if p.free() < lot.ask {
                b.pair(
                    "Buy blocked",
                    Alert,
                    format!("Short by {}", usd(lot.ask - p.free())),
                );
            } else {
                b.pair("Loan balance due", Heading, usd(lot.loan.due()));
            }
        });
        "←→ or 1-2 choose   Enter close shift".into()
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
            self.pair(
                if receipt.cleared() {
                    "SHIFT CLEARED!"
                } else {
                    "TARGET MISSED"
                },
                Heading,
                format!("Goal {} in both endings", app.shift.target()),
            );
        }
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("YOUR DESK");
            a.gap();
            let [x, y] = fills.lots().map(|lot| bid_name(lot.bid));
            a.pair(
                format!("A {x}   B {y}"),
                Heading,
                if fills.tokens() > 0 {
                    exit_name(p.exit())
                } else {
                    "No inventory"
                },
            );
            a.pair("Lot purchases", Body, usd(Money::ZERO - fills.paid()));
            a.pair("Local sale", Heading, signed(p.local()));
            a.pair("Reservations", Body, usd(Money::ZERO - fills.fees()));
            if let Some([down, up]) = p.delivery() {
                a.pair(
                    "Bridge sale",
                    Heading,
                    format!("{} / {}", signed(down.sale), signed(up.sale)),
                );
                if p.exit() == Exit::Hedged {
                    a.pair(
                        "Short incl. costs",
                        Heading,
                        format!("{} / {}", signed(down.hedge), signed(up.hedge)),
                    );
                }
            }
            a.pair(
                "C resale spread",
                Heading,
                if receipt.recovery == LateRecovery::Listed {
                    "Passed".into()
                } else {
                    signed(p.late().spread())
                },
            );
            b.rule("LOWER RESULT COUNTS");
            b.gap();
            b.pair("Selloff", Heading, signed(receipt.profit[0]));
            b.pair("Rally", Heading, signed(receipt.profit[1]));
            b.total("SCORE", receipt.score());
            b.gap();
            let lesson = match receipt.recovery {
                LateRecovery::Listed if p.free() < p.late().ask => {
                    "C stayed listed. Your margin was still locked."
                }
                LateRecovery::Listed => "C stayed listed. The vault must wait for a sale.",
                LateRecovery::Sold { .. } if p.late().spread() < Money::ZERO => {
                    "You sold C below cost. The put only covers the loan."
                }
                LateRecovery::Sold { .. } => "You kept the spread. The put topped up the vault.",
            };
            b.para(Net, lesson);
        });
        if duel {
            "Tab player   V vault   C card   R rematch   Enter menu".into()
        } else {
            let next = if !receipt.cleared() {
                "retry"
            } else if app.shift.number() == SHIFTS.len() {
                "menu"
            } else {
                "next shift"
            };
            format!("Enter {next}   R replay   V vault   D duel   C card")
        }
    }

    pub(super) fn vault(&mut self, r: Receipt) {
        let fills = r.position.fills();
        self.pair("LOAN RECOVERY", Net, "Separate from your score");
        self.blank();
        self.pair_panels(|a, b| {
            a.rule("A + B   /   SETTLED");
            a.pair("Due per loan", Heading, usd(fills.loan().due()));
            for (i, award) in fills.lots().into_iter().enumerate() {
                let rec = award.recovery;
                a.pair(
                    format!("{}   Sale + put", ["A", "B"][i]),
                    Bright,
                    format!("{} + {}", usd(award.price), usd(fills.put())),
                );
                a.pair("    Vault receives", Body, usd(rec.vault));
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
                        "No sale, no distribution. Principal stays outstanding. \
                        No loss has been realized.",
                    );
                }
                LateRecovery::Sold { at_sale, after } => {
                    b.pair("At resolution", Body, usd(at_sale.vault));
                    b.pair("Late put", Heading, usd(r.put));
                    b.pair("    Vault top-up", Bright, usd(after.vault - at_sale.vault));
                    b.pair("    Borrower surplus", Net, usd(after.surplus));
                    b.pair("Vault total", Bright, usd(after.vault));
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
                    "Buyer short · {LOT} at ${} · cover ${} or ${} · cost {HEDGE_COST}",
                    fills.settlement(),
                    down.short_close,
                    up.short_close
                ),
            );
        }
    }
}

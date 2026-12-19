use floor_engine::{
    Money,
    last_bid::{
        BRIDGE_MINUTES,
        Bid::{self, High, Low, Pass},
        C_BID_MINUTE, C_HEAD_START_MINUTES, CASH, Exit, LOT, LateRecovery, MARGIN, SHIFTS, Shift,
        practice::{Route, five},
    },
};

#[test]
fn archived_quotes_charge_for_shared_liquidity_once() {
    let single = Route::ViaHype.quote(false);
    let split = Route::Split.quote(false);
    let combined = Route::Split.quote(true);
    assert_eq!(single.benchmark, Money::dollars(2397));
    assert_eq!(single.cost.micros(), 2_325_090_000);
    assert_eq!(single.gross().micros(), -13_749_691);
    assert_eq!(split.direct.micros(), 587_601_944);
    assert_eq!(split.via_hype.micros(), 1_752_366_247);
    assert_eq!(split.gross().micros(), 14_878_191);
    assert_eq!(five().gross().micros(), 9_799_883);
    assert_eq!(combined.cost, split.cost + five().cost);
    assert_eq!(combined.via_hype, single.via_hype);
    assert_eq!(combined.gross().micros(), -7_420_247);
    assert_eq!((combined.gross() - split.gross()).micros(), -22_298_438);
    assert_eq!(
        Route::ViaHype.quote(true).proceeds().micros(),
        2_423_620_740
    );
}

#[test]
fn promises_are_reserved_before_rivals_or_prices_are_known() {
    assert_eq!(Low.reserve(), Money::cents(59_375));
    assert_eq!(High.reserve() + Low.reserve(), CASH);
    assert_eq!(High.shortfall_with(Low), None);
    assert_eq!(High.shortfall_with(High), Some(Money::cents(1250)));
    assert_eq!(Shift::Double.lock([High, High]), Err(Money::cents(1250)));
    let fills = Shift::Double.lock([Low, Low]).unwrap();
    let [a, b] = fills.lots();
    assert!(!a.ours && b.ours);
    assert_eq!(a.price, Money::dollars(576));
    assert_eq!(fills.paid(), Money::dollars(570));
    assert_eq!(fills.fees(), Money::dollars(2));
    assert_eq!(fills.tokens(), LOT);
    let lost = Shift::Double.lock([Low, Pass]).unwrap();
    assert_eq!(lost.tokens(), 0);
    assert_eq!(lost.fees(), Money::dollars(1));
    assert!(lost.route(Exit::Bridge).is_none());
    assert!(lost.route(Exit::Hedged).is_none());
    let position = lost.route(Exit::Local).unwrap();
    assert_eq!(position.free(), CASH);
    assert_eq!(position.finish(false).unwrap().score(), Money::dollars(-1));
}

#[test]
fn lot_c_reaches_94_percent_halfway_through_the_one_hour_bridge() {
    assert_eq!(BRIDGE_MINUTES, 60);
    assert_eq!(C_BID_MINUTE, 30);
    assert_eq!(C_HEAD_START_MINUTES + C_BID_MINUTE, 72);
    let fills = Shift::Double.lock([High, Low]).unwrap();
    assert_eq!(fills.paid(), Money::dollars(1152));
    let local = fills.route(Exit::Local).unwrap();
    assert_eq!(local.local(), Money::dollars(1130));
    assert_eq!(local.local_split(), Some([594, 536].map(Money::dollars)));
    let open = fills.route(Exit::Bridge).unwrap();
    assert_eq!(open.local_split(), None);
    let bought = open.finish(true).unwrap();
    assert_eq!(bought.sale_parts(), [594, 525, 579].map(Money::dollars));
    assert_eq!(bought.sales(), Money::dollars(1698));
    assert_eq!(bought.purchases(), Money::dollars(1716));
    assert_eq!(
        open.finish(false).unwrap().improvement(false),
        Some(floor_engine::last_bid::Improvement::BuyC(Money::dollars(
            15
        )))
    );
    let hedged = fills.route(Exit::Hedged).unwrap();
    assert_eq!(open.local(), Money::dollars(594));
    assert_eq!(open.late().ask, Money::dollars(564));
    assert_eq!(hedged.free(), open.free() - MARGIN);
    assert_eq!(hedged.free(), Money::dollars(542));
    assert_eq!(hedged.finish(true).unwrap_err(), Money::dollars(22));
    assert!(!matches!(
        hedged.finish(false).unwrap().improvement(true),
        Some(floor_engine::last_bid::Improvement::BuyC(_))
    ));
    assert_eq!(
        hedged.delivery().unwrap().map(|d| d.hedge),
        [65, -50].map(Money::dollars)
    );
    assert_eq!(
        hedged.finish(false).unwrap().profit,
        [Money::dollars(30); 2]
    );
    assert_eq!(
        open.finish(true).unwrap().profit,
        [-20, 95].map(Money::dollars)
    );
}

#[test]
fn late_cash_reduces_the_vault_claim_only_after_a_sale() {
    let position = Shift::Double
        .lock([Pass, Low])
        .unwrap()
        .route(Exit::Local)
        .unwrap();
    let lot = position.late();
    assert_eq!(lot.loan.strike, 120);
    assert!(lot.loan.eligible());
    assert_eq!(lot.loan.due(), Money::dollars(570));
    assert_eq!(lot.ask, Money::dollars(564));
    assert_eq!(lot.shortfall(lot.ask), None);
    let micro = Money::from_micros(1);
    assert_eq!(lot.shortfall(lot.ask - micro), Some(micro));
    let pass = position.finish(false).unwrap();
    let buy = position.finish(true).unwrap();
    assert_eq!(pass.recovery, LateRecovery::Listed);
    assert_eq!(pass.put, Money::dollars(30));
    let LateRecovery::Sold { at_sale, after } = buy.recovery else {
        panic!()
    };
    assert_eq!(at_sale.vault, lot.ask);
    assert_eq!(
        at_sale.principal_loss + at_sale.missed_interest,
        Money::dollars(6)
    );
    assert_eq!(after.vault, lot.loan.due());
    assert_eq!(after.surplus, Money::dollars(24));
    assert_eq!(after.vault - at_sale.vault + after.surplus, buy.put);
    assert_eq!(buy.score() - pass.score(), Money::dollars(15));
    assert_eq!(buy.score(), Money::dollars(38));
}

#[test]
fn exhaustive_solver_checks_both_endings_and_unique_best_routes() {
    for (shift, (expected, route)) in
        SHIFTS
            .into_iter()
            .zip([(38, Exit::Local), (37, Exit::Hedged), (53, Exit::Bridge)])
    {
        let mut outcomes = Vec::new();
        for a in Bid::ALL {
            for b in Bid::ALL {
                let Ok(fills) = shift.lock([a, b]) else {
                    assert_eq!([a, b], [High, High]);
                    continue;
                };
                assert_eq!(fills.loan().due(), Money::dollars(590));
                assert!(fills.loan().eligible());
                for lot in fills.lots() {
                    assert_eq!(
                        lot.recovery.vault + lot.recovery.surplus,
                        lot.price + fills.put()
                    );
                    assert!(
                        lot.price
                            <= if lot.ours {
                                lot.bid.reserve()
                            } else {
                                High.reserve()
                            }
                    );
                }
                for exit in Exit::ALL {
                    let Some(position) = fills.route(exit) else {
                        continue;
                    };
                    let margin = if exit == Exit::Hedged {
                        MARGIN
                    } else {
                        Money::ZERO
                    };
                    assert_eq!(
                        position.free(),
                        CASH - fills.paid() + position.local() - margin
                    );
                    for buy in [false, true] {
                        let Ok(receipt) = position.finish(buy) else {
                            assert!(buy && position.free() < position.late().ask);
                            continue;
                        };
                        assert_eq!(receipt.score(), *receipt.profit.iter().min().unwrap());
                        assert_eq!(
                            receipt.sales() - receipt.purchases() - fills.fees(),
                            receipt.score()
                        );
                        assert_eq!(
                            receipt.cleared(),
                            receipt.profit.iter().all(|n| *n >= shift.target())
                        );
                        outcomes.push(receipt);
                    }
                }
            }
        }
        let best = outcomes.iter().map(|r| r.score()).max().unwrap();
        assert_eq!(best, Money::dollars(expected));
        assert_eq!(outcomes.iter().filter(|r| r.score() == best).count(), 1);
        assert!(best >= shift.target());
        assert!(
            outcomes
                .iter()
                .filter(|r| r.cleared())
                .all(|r| r.position.exit() == route)
        );
        if shift == Shift::Double {
            assert_eq!(outcomes.len(), 34);
            assert_eq!(outcomes.iter().filter(|r| r.cleared()).count(), 2);
        }
    }
}

/// Score openings by activity, not by screen position. Give every opening
/// the best continuation, even when comparing it against a simple policy.
#[test]
fn generated_markets_reward_different_bids_and_preserving_cash() {
    use std::collections::HashMap;
    let openings = [
        [Pass, Pass],
        [Pass, Low],
        [Pass, High],
        [Low, Pass],
        [Low, Low],
        [Low, High],
        [High, Pass],
        [High, Low],
    ];
    for shift in SHIFTS {
        let mut forced = [0; 3];
        let mut clear_counts = [0; 8];
        let mut head_to_head = [[0i32; 8]; 8];
        let mut cash_required = 0;
        let mut common = HashMap::new();
        let mut exit_wins = [0; 3];
        let mut risks = [[false; 2]; 2];
        let mut risky_discount = [0; 2];
        for code in 1..=9999 {
            let ranges = shift.indications(code);
            let busy = usize::from(ranges[1].starts_with("Busy"));
            let mut scores = [Money::ZERO; 8];
            let mut inventory = 0;
            let mut greedy_clear = false;
            let mut winners = 0u8;
            for (i, mut bids) in openings.into_iter().enumerate() {
                bids.swap(0, busy);
                let f = shift.lock_market(code, bids).unwrap();
                if openings[i] == [High, Low] {
                    let lots = f.lots();
                    risks[0][usize::from(lots[busy].ours)] = true;
                    risks[1][usize::from(lots[1 - busy].ours)] = true;
                    for (range, lot) in ranges.into_iter().zip(lots) {
                        let (min, max) = range
                            .split_whitespace()
                            .last()
                            .unwrap()
                            .trim_end_matches('%')
                            .split_once('-')
                            .unwrap();
                        assert!(
                            (min.parse::<i32>().unwrap()..=max.parse().unwrap())
                                .contains(&lot.rival)
                        );
                    }
                }
                let mut best = Money::from_micros(i64::MIN);
                // Break immediate ties in the greedy player's favor.
                let mut greedy = None;
                for (j, exit) in Exit::ALL.into_iter().enumerate() {
                    let Some(p) = f.route(exit) else { continue };
                    let reconcile = |r: floor_engine::last_bid::Receipt| {
                        assert_eq!(r.sales() - r.purchases() - f.fees(), r.score());
                        r.score()
                    };
                    let base = reconcile(p.finish(false).unwrap());
                    let score = p.finish(true).map_or(base, |r| base.max(reconcile(r)));
                    best = best.max(score);
                    greedy = greedy.max(Some((base, score)));
                    if score >= shift.target() && f.tokens() > 0 {
                        exit_wins[j] += 1;
                    }
                }
                greedy_clear |= greedy.unwrap().1 >= shift.target();
                scores[i] = best;
                if best >= shift.target() {
                    inventory |= 1 << (f.tokens() / LOT);
                    winners |= 1 << i;
                    clear_counts[i] += 1;
                }
            }
            assert_ne!(winners, 0, "{shift:?} #{code}");
            // When a guaranteed 97% fill can clear, there should still be
            // markets where bidding 95% risks the clear for a better score.
            let [_, discounted, certain, ..] = scores;
            if ranges[1 - busy].contains("94-96%") && certain >= shift.target() {
                if discounted < shift.target() {
                    risky_discount[0] += 1;
                } else if discounted > certain {
                    risky_discount[1] += 1;
                }
            }
            if let Some(i) = [1, 2, 4].iter().position(|&mask| mask == inventory) {
                forced[i] += 1;
            }
            cash_required += usize::from(!greedy_clear);
            // Two identical briefings must admit a common winning opening.
            let shared = common
                .entry((ranges, shift.outlook(code)))
                .or_insert(u8::MAX);
            *shared &= winners;
            assert_ne!(
                *shared, 0,
                "indistinguishable openings on {shift:?} #{code}"
            );
            for (i, &left) in scores.iter().enumerate() {
                for (j, &right) in scores.iter().enumerate() {
                    head_to_head[i][j] += left.cmp(&right) as i32;
                }
            }
        }
        println!(
            "{shift:?}: required 0/1/2 lots {forced:?}, cash required {cash_required}, clears {clear_counts:?}"
        );
        assert!(forced.into_iter().all(|n| n >= 1000));
        assert!(cash_required >= 1000);
        assert!(exit_wins.into_iter().all(|n| n >= 1000));
        assert_eq!(risks, [[true; 2]; 2]);
        assert!(risky_discount.into_iter().all(|n| n >= 300));
        assert!(clear_counts.into_iter().all(|n| n < 7500));
        for (opening, row) in openings.into_iter().zip(head_to_head) {
            assert!(
                row.into_iter().any(|margin| margin < 0),
                "{shift:?} {opening:?} unbeaten"
            );
        }
    }
}

#[test]
fn third_hints_play_all_fixed_rounds_and_numbered_markets() {
    use floor_engine::last_bid::practice::Route;
    assert_eq!(Route::suggested(), Route::Split);
    assert!(!Route::Split.buy_extra() && !Route::ViaHype.buy_extra());
    for s in SHIFTS {
        for code in 0..=9999 {
            let bids = s.suggest_bids(code, false);
            let f = s.lock_market(code, bids).unwrap();
            let p = f.route(f.best_sale(false).0).unwrap();
            let r = p.finish(p.buy_next()).unwrap();
            assert!(r.cleared(), "{s:?} {code}");
            assert_eq!(r.sales() - r.purchases() - f.fees(), r.score());
            if code == 0 {
                let expected = [
                    ([Bid::Pass, Bid::Low], Exit::Local, true, 38),
                    ([Bid::Low, Bid::High], Exit::Hedged, false, 37),
                    ([Bid::Low, Bid::High], Exit::Bridge, true, 53),
                ][s.number() - 1];
                assert_eq!(
                    (bids, p.exit(), p.buy_next(), r.score()),
                    (
                        expected.0,
                        expected.1,
                        expected.2,
                        Money::dollars(expected.3)
                    )
                );
            }
        }
    }
}

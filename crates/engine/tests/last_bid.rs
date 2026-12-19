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

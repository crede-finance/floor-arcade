use floor_engine::{
    Money,
    last_bid::{
        Bid::{self, *},
        hypercore::{
            BANK, Block, DEPOSIT, Desk, LOTS, Miss,
            Route::{self, *},
            TARGET, Terms,
        },
    },
};

fn open(stocked: bool) -> Desk {
    Desk::new(Terms {
        stocked,
        premium: Some(Money::dollars(3)),
    })
}

#[test]
fn replenishment_is_not_a_second_sale() {
    let mut desk = open(true);
    let after = BANK - DEPOSIT + Money::cents(390);
    desk.submit(High, Stock).unwrap();
    assert_eq!(desk.cash(), after);
    assert_eq!(desk.pending().collect::<Vec<_>>(), [(60, Stock)]);
    let draft = desk;
    assert_eq!(desk.submit(High, Stock), Err(Block::NoStock));
    assert_eq!(draft, desk);
    desk.submit(Pass, Local).unwrap();
    assert!(desk.stocked());
    assert_eq!(desk.cash(), after);
    desk.submit(Low, Stock).unwrap();
    assert_eq!(desk.cash(), after - Money::cents(3437));
    desk.submit(Pass, Local).unwrap();
    assert_eq!(desk.cash(), BANK + Money::cents(390 - 3437));
    assert_eq!(desk.pending().count(), 0);
}

#[test]
fn native_waits_for_credit_and_can_cost_the_next_auction() {
    let mut desk = open(false);
    desk.submit(High, Native).unwrap();
    assert_eq!(desk.realized(0), None);
    assert_eq!(desk.cash(), BANK - Money::cents(71491));
    desk.submit(High, Native).unwrap();
    assert_eq!(desk.realized(0), Some(Money::cents(-99)));
    assert_eq!(desk.realized(1), None);
    assert_eq!(desk.cash(), BANK - Money::cents(99 + 75012));
    assert_eq!(desk.pending().collect::<Vec<_>>(), [(90, Native)]);
    let before = desk;
    assert_eq!(
        desk.submit(Low, Instant),
        Err(Block::Cash(Money::cents(8304)))
    );
    assert_eq!(desk, before);
    desk.submit(Pass, Local).unwrap();
    assert!(matches!(desk.submit(High, Local), Err(Block::Cash(_))));
    assert!(desk.check(Low, Instant).is_ok());
    desk.submit(Pass, Local).unwrap();
    assert_eq!(desk.cash(), BANK + Money::cents(591 - 99));
}

#[test]
fn funded_instant_exit_pays_once_after_buying_the_same_lot() {
    let mut desk = open(false);
    for _ in 0..2 {
        desk.submit(Pass, Local).unwrap();
    }
    let after = BANK - Money::cents(83193) + Money::cents(79456);
    assert_eq!(desk.cash_after_win(Low, Instant), Some(after));
    desk.submit(Low, Instant).unwrap();
    assert_eq!(desk.realized(2), Some(Money::cents(-3737)));
    assert_eq!(desk.cash(), after);
    assert_eq!(desk.pending().count(), 0);
    desk.submit(Pass, Local).unwrap();
    assert_eq!(desk.cash(), after);
}

#[test]
fn competitors_take_good_spreads_and_leave_the_residual() {
    assert_eq!(LOTS.map(|l| l.rival()), [96, 96, 89, 94]);
    let mut desk = open(false);
    for _ in 0..2 {
        desk.submit(Low, Native).unwrap();
    }
    assert_eq!(desk.cash(), BANK);
    assert_eq!(desk.pending().count(), 0);
    desk.submit(Low, Native).unwrap();
    assert!(matches!(desk.check(Low, Local), Err(Block::Cash(_))));
    assert_eq!(Desk::standing_profit(), Money::cents(-3746));
    let mut instant = open(false);
    instant.submit(High, Instant).unwrap();
    assert_eq!(instant.cash(), BANK + Money::cents(90));
}

#[test]
fn every_setup_can_clear_and_all_legal_paths_reconcile() {
    fn best(desk: Desk) -> Money {
        let Some(lot) = desk.lot() else {
            assert_eq!(desk.history().count(), LOTS.len());
            assert_eq!(desk.pending().count(), 0);
            assert_eq!(desk.stocked(), desk.terms().stocked);
            let total = (0..LOTS.len()).fold(BANK, |sum, i| sum + desk.realized(i).unwrap());
            assert_eq!(desk.cash(), total);
            return total - BANK;
        };
        let mut top = Money::ZERO;
        for bid in Bid::ALL {
            for route in Route::ALL {
                let available = match route {
                    Local | Native => true,
                    Instant => desk.terms().premium.is_some(),
                    Stock => desk.stocked(),
                };
                assert_eq!(desk.route_block(route).is_none(), available);
                let legal = bid == Pass || (lot.cost(bid) <= desk.cash() && available);
                assert_eq!(desk.check(bid, route).is_ok(), legal);
                assert_eq!(
                    desk.cash_after_win(bid, route).is_some(),
                    legal && bid != Pass
                );
                let mut child = desk;
                assert_eq!(
                    child.submit(bid, route).is_ok(),
                    legal,
                    "{desk:?} {bid:?} {route:?}"
                );
                if legal {
                    assert_eq!(child.history().count(), desk.history().count() + 1);
                    assert!(child.cash() >= Money::ZERO);
                    top = top.max(best(child));
                } else {
                    assert_eq!(child, desk);
                }
            }
        }
        top
    }
    for stocked in [false, true] {
        for premium in [None, Some(Money::ZERO), Some(Money::dollars(3))] {
            let mut desk = Desk::new(Terms { stocked, premium });
            let optimum = best(desk);
            assert!(optimum >= TARGET);
            for _ in LOTS {
                assert_eq!(desk.closing_profit(), None);
                assert_eq!(desk.miss(), None);
                let (bid, route) = desk.suggested().unwrap();
                desk.submit(bid, route).unwrap();
            }
            assert_eq!(desk.suggested(), None);
            assert_eq!(desk.closing_profit(), Some(optimum));
            assert_eq!(desk.miss(), None);
        }
    }
}

#[test]
fn closing_advice_names_the_biggest_loss_or_a_funded_opportunity() {
    let mut desk = open(false);
    for _ in LOTS {
        desk.submit(Pass, Local).unwrap();
    }
    assert_eq!(
        desk.miss(),
        Some(Miss::Opportunity {
            lot: 4,
            missed: true,
            extra: LOTS[3].local - LOTS[3].cost(Low),
            bid: Low,
            route: Local
        })
    );
    let mut desk = open(false);
    for bid in [High, Pass, Low, Pass] {
        desk.submit(bid, Native).unwrap();
    }
    assert_eq!(
        desk.miss(),
        Some(Miss::Loss {
            lot: 3,
            amount: Money::cents(3746)
        })
    );
}

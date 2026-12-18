use floor_engine::*;
use std::collections::{BTreeMap, BTreeSet};

fn tape(level: Level, seed: u32) -> Tape {
    let Puzzle::Path(tape) = level.board(seed).puzzle else {
        panic!("expected price puzzle")
    };
    tape
}

#[test]
fn published_outlooks_match_the_brief_and_keep_the_draw_private() {
    for level in [Level::Squeeze, Level::House] {
        let board = level.board(0);
        let Puzzle::Path(path) = board.puzzle else {
            unreachable!()
        };
        let Some(Outlook::Forecast { low, high }) = path.outlook() else {
            panic!("missing forecast on {level:?}");
        };
        assert!(
            board
                .brief
                .contains(&format!("Forecast ${low} to ${high}."))
        );
        assert!((low..=high).contains(&path.play(0, &[]).unwrap().price));
    }
    for level in [Level::Bell, Level::Futures] {
        let low = tape(level, 0);
        let high = tape(level, 1);
        assert_ne!(low.finish, high.finish);
        assert_eq!(low.outlook(), high.outlook());
        assert!(matches!(low.outlook(), Some(Outlook::Bell { .. })));
    }
}

#[test]
fn every_board_starts_unsolved_and_has_choices() {
    for seed in [0, 1] {
        let mut singles = BTreeMap::<_, BTreeSet<_>>::new();
        for level in LEVELS.into_iter().chain([Level::Practice]) {
            match level.board(seed).puzzle {
                Puzzle::Path(tape) => {
                    for i in 0..tape.loans.len() {
                        assert!(tape.loans[i].eligible());
                        assert!(
                            tape.play(i, &[]).unwrap().miss.is_some(),
                            "{level:?} opens solved"
                        );
                    }
                    let wins = tape.solutions().collect::<Vec<_>>();
                    let paths = wins
                        .iter()
                        .map(|s| (s.first.a, s.first.b, s.second.map(|p| (p.a, p.b))))
                        .collect::<BTreeSet<_>>();
                    assert!(paths.len() >= 2, "{level:?} has {paths:?}");
                    if level == Level::Double {
                        assert!(wins.iter().all(|s| s.second.is_some()));
                    }
                    if level != Level::Practice {
                        for s in wins.iter().filter(|s| s.second.is_none()) {
                            singles
                                .entry((s.first.a + 1, s.first.b + 1))
                                .or_default()
                                .insert(level.title());
                        }
                    }
                    for s in wins {
                        let base = tape.play(s.offer, &[]).unwrap();
                        let plan: Vec<_> = std::iter::once(s.first).chain(s.second).collect();
                        let replay = tape.play(s.offer, &plan).unwrap();
                        assert_eq!((base.price, base.cost()), (replay.price, replay.cost()));
                    }
                }
                Puzzle::Decision(desk) => {
                    let reports: Vec<_> = (0..desk.choices().len())
                        .map(|i| desk.play(i).unwrap())
                        .collect();
                    assert!(reports.iter().any(|r| r.miss.is_some()));
                    assert!(
                        reports.iter().any(|r| r.miss.is_none() && r.efficient),
                        "{desk:?}"
                    );
                    assert!(desk.play(reports.len()).is_none());
                }
            }
        }
        assert!(
            singles.values().all(|boards| boards.len() <= 2),
            "{singles:?}"
        );
    }
}

#[test]
fn changing_strike_changes_the_sale_line_for_equal_proceeds() {
    let puzzle = tape(Level::Squeeze, 0);
    let path = [Swap { a: 5, b: 6 }];
    assert!(
        puzzle
            .loans
            .iter()
            .all(|l| l.cash() == Money::dollars(6250))
    );
    assert!(puzzle.play(1, &path).unwrap().miss.is_none());
    assert!(puzzle.play(2, &path).unwrap().sale.is_some());
    assert_eq!(
        puzzle
            .solutions()
            .map(|s| s.offer)
            .collect::<BTreeSet<_>>()
            .len(),
        2
    );
}

#[test]
fn the_bell_changes_receipts_but_never_the_best_plan() {
    for level in [Level::Futures, Level::Bell] {
        let best = |seed| {
            tape(level, seed)
                .solutions()
                .min_by_key(|s| s.efficiency)
                .unwrap()
        };
        assert_eq!(best(0), best(1));
        let offer = 2;
        assert_eq!(best(0).offer, offer);
        let cost = |seed| tape(level, seed).play(offer, &[]).unwrap().cost().micros();
        assert_ne!(cost(0), cost(1));
        assert_eq!(best(0).efficiency.cost.micros(), (cost(0) + cost(1)) / 2);
    }
}

#[test]
fn a_year_of_dailies_has_different_optimal_strikes_per_template() {
    let mut strikes = BTreeMap::<_, BTreeSet<_>>::new();
    let mut orders = BTreeSet::new();
    for day in 2461400..2461765 {
        let Board { level, puzzle, .. } = daily(day);
        let Puzzle::Path(t) = puzzle else {
            panic!("daily must have a path")
        };
        orders.insert(t.cards.iter().map(|c| c.change).collect::<Vec<_>>());
        assert!(
            t.loans
                .iter()
                .enumerate()
                .all(|(i, _)| t.play(i, &[]).unwrap().miss.is_some())
        );
        // All choices here have the same debt, so any safe path works with every eligible strike.
        let best = t.solutions().min_by_key(|s| s.efficiency).unwrap();
        strikes.entry(level.title()).or_default().insert(best.offer);
        let Puzzle::Path(other) = daily(day).puzzle else {
            unreachable!()
        };
        assert_eq!((t.cards, t.finish), (other.cards, other.finish));
    }
    assert!(
        orders.len() >= 300,
        "only {} distinct daily paths",
        orders.len()
    );
    assert_eq!(strikes.len(), 2);
    assert!(strikes.values().all(|choices| choices.len() > 1));
}

#[test]
fn honest_costs_and_meaningful_stars() {
    let r = tape(Level::Bounce, 0)
        .play(0, &[Swap { a: 0, b: 4 }])
        .unwrap();
    assert_eq!(r.sale, Some(3));
    assert_eq!(r.margin_interest().to_string(), "$6.90");
    assert_eq!(r.missed_move().unwrap().to_string(), "$1616.37");
    assert_eq!(r.cost().to_string(), "$46.62");
    let house = tape(Level::House, 0);
    let s = house.solutions().next().unwrap();
    let loan = house.loans[s.offer];
    assert_eq!(loan.payout(170), Money::dollars(50));
    assert_eq!(loan.premium, Money::cents(11946));
    assert_eq!(
        [
            stars(false, 1, 0),
            stars(true, 1, 1),
            stars(true, 2, 0),
            stars(true, 1, 0)
        ],
        [1, 2, 2, 3]
    );
}

#[test]
fn default_decisions_separate_claims_and_unsold_lots() {
    let output = |desk: Desk, i| desk.play(i).unwrap().lines().join(" ");
    assert!(output(Desk::Storm, 0).contains("outstanding"));
    assert!(output(Desk::Storm, 2).contains("Loan loss $700   Missed interest $16.30"));
    assert!(output(Desk::BuyBack, 2).contains("rival won"));
    assert!(output(Desk::BuyBack, 3).contains("Saved $716.30"));
    assert!(output(Desk::Surplus, 2).contains("Lender receives $8,400 of $8,400   Surplus $0"));
    assert!(output(Desk::Credit, 1).contains("Remaining loan loss $1,000"));
    assert!(output(Desk::Credit, 2).contains("Extra to borrower $3,000"));
}

#[test]
fn submitted_terms_survive_every_desk_and_only_sales_create_a_clearing() {
    for level in LEVELS {
        let Puzzle::Decision(desk) = level.board(0).puzzle else {
            continue;
        };
        for (i, choice) in desk.choices().into_iter().enumerate() {
            let report = desk.play(i).unwrap();
            let quoted = match choice {
                Choice::Borrow { loan, .. } | Choice::Fund { loan, .. } => loan,
                Choice::Walk | Choice::Repay | Choice::Limit(_) => desk.loan(),
            };
            assert_eq!(report.loan(), quoted);
            match report.outcome {
                DeskOutcome::Unfunded { .. }
                | DeskOutcome::Listed { .. }
                | DeskOutcome::Repaid { .. }
                | DeskOutcome::Borrowed { .. } => {
                    assert!(report.clearing().is_none());
                }
                DeskOutcome::Funded {
                    clearing,
                    late_put,
                    late,
                } => {
                    assert_eq!(clearing.market.put, Money::ZERO);
                    assert_eq!(late_put, Money::dollars(3000));
                    let at_sale = clearing.market.resolve(clearing.sale);
                    assert_eq!(
                        late.vault + late.surplus,
                        at_sale.vault + at_sale.surplus + late_put
                    );
                }
                DeskOutcome::Rebuy { clearing, purchase } => {
                    let sale = clearing.sale;
                    let net = sale.price - clearing.market.resolve(sale).surplus;
                    assert_eq!(purchase, (sale.bidder == 1).then_some(net));
                }
                DeskOutcome::Sold(clearing) => {
                    let recovery = clearing.market.resolve(clearing.sale);
                    assert_eq!(
                        recovery.vault + recovery.surplus,
                        clearing.sale.price + clearing.market.put
                    );
                }
            }
        }
    }
}

#[test]
fn practice_and_near_misses_explain_the_actual_threshold() {
    let practice = tape(Level::Practice, 0);
    let warm = practice.play(0, &[]).unwrap();
    assert_eq!(warm.sale, Some(1));
    assert_eq!((warm.candles[1].low, warm.candles[1].close), (157, 178));
    assert_eq!(practice.solutions().count(), 2);
    let mut week = tape(Level::Bounce, 0);
    week.cards.swap(0, 3);
    let preview = week.play(0, &[]).unwrap();
    assert_eq!(
        preview.miss.as_deref(),
        Some(
            "No sale. Day 1 dipped to $158, $0.46 above the sale line. Make that day start lower."
        )
    );
    assert!(week.play(0, &[Swap { a: 1, b: 1 }]).is_none());
    assert!(week.play(1, &[]).is_none());
    assert!(week.play(0, &[Swap { a: 0, b: 7 }]).is_none());
    let loan = week.loans[0];
    assert!(
        !Loan {
            strike: 132,
            ..loan
        }
        .eligible()
    );
    assert!(
        !Loan {
            premium: loan.principal,
            ..loan
        }
        .eligible()
    );
}

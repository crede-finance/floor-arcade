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
                    let reports: Vec<_> = desk
                        .available_choices()
                        .into_iter()
                        .map(|i| desk.play(i).unwrap())
                        .collect();
                    assert!(reports.iter().any(|r| r.miss.is_some()));
                    assert!(
                        reports.iter().any(|r| r.miss.is_none() && r.efficient),
                        "{desk:?}"
                    );
                    assert!(desk.play(desk.choices().len()).is_none());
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
fn each_playable_desk_choice_reaches_its_own_receipt() {
    use Action::*;
    for level in LEVELS {
        let board = level.board(0);
        let Puzzle::Decision(desk) = board.puzzle else {
            continue;
        };
        let enabled = desk.available_choices();
        for i in 0..desk.choices().len() {
            let report = desk.play(i).unwrap();
            let blocked = matches!(
                report.outcome,
                DeskOutcome::Listed { .. } | DeskOutcome::Unfunded { .. }
            );
            assert_eq!(enabled.contains(&i), !blocked, "{level:?} row {i}");
            let mut round = Round::new(board.clone());
            assert!(matches!(round.phase, Phase::Choose(j) if j == enabled[0]));
            if blocked {
                assert!(!round.act(Pick(i)));
                assert!(matches!(round.phase, Phase::Choose(j) if j == enabled[0]));
                // Even a stale selection supplied by another client cannot submit.
                round.phase = Phase::Choose(i);
                assert!(!round.act(Confirm));
                assert_eq!(round.attempts, 0);
                continue;
            }
            assert!(round.act(Pick(i)));
            assert!(matches!(round.phase, Phase::Choose(j) if i == j));
            assert!(round.act(Confirm));
            let Phase::Result(Receipt::Decision(result)) = round.phase else {
                panic!("{level:?} row {i} did not finish")
            };
            assert_eq!(result.loan(), report.loan());
            assert_eq!(result.lines(), report.lines());
            assert_eq!(result.miss, report.miss);
            assert_eq!(round.attempts, 1);
        }
    }
}

#[test]
fn quotes_skip_ineligible_loans_but_keep_failed_goals_inspectable() {
    use Action::*;
    let mut board = Level::Bell.board(0);
    // A funded loan with insufficient downside protection can be inspected.
    assert_eq!(board.puzzle.available_choices(), [0, 1, 2]);
    let Puzzle::Path(tape) = &mut board.puzzle else {
        unreachable!()
    };
    // Synthetic terms outside the buffered limit, independent of the bell.
    tape.loans[1].principal = tape.loans[1].ceiling();
    assert_eq!(board.puzzle.available_choices(), [0, 2]);
    let mut round = Round::new(board.clone());
    assert!(!round.act(Pick(1)));
    assert!(round.act(Cycle));
    assert!(matches!(round.phase, Phase::Choose(2)));
    assert!(round.act(Previous));
    assert!(matches!(round.phase, Phase::Choose(0)));

    let Puzzle::Path(tape) = &mut board.puzzle else {
        unreachable!()
    };
    tape.loans[0].principal = tape.loans[0].ceiling();
    let mut round = Round::new(board);
    assert!(matches!(round.phase, Phase::Choose(2)));
    assert!(!round.act(Cycle));
    assert!(!round.act(Previous));
    assert!(!round.act(Confirm));
    assert!(matches!(round.phase, Phase::Choose(2)));
    assert_eq!(round.attempts, 0);

    // A single eligible offer that meets the targets still locks in one key.
    let mut board = Level::Bell.board(0);
    let Puzzle::Path(tape) = &mut board.puzzle else {
        unreachable!()
    };
    for i in [0, 2] {
        tape.loans[i].principal = tape.loans[i].ceiling();
    }
    let mut round = Round::new(board);
    assert!(round.act(Confirm));
    assert!(matches!(round.phase, Phase::Arrange(p) if p.offer == 1));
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
        let offer = if level == Level::Bell { 1 } else { 2 };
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
    let mut cheaper = 0;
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
        let Goal::Hedge { cash, .. } = t.goal else {
            panic!()
        };
        let highest = t
            .loans
            .iter()
            .rposition(|loan| loan.cash() >= cash)
            .unwrap();
        cheaper += usize::from(best.offer < highest);
        strikes.entry(level.title()).or_default().insert(best.offer);
        let Puzzle::Path(other) = daily(day).puzzle else {
            unreachable!()
        };
        assert_eq!(
            (t.cards, t.finish, t.loans),
            (other.cards, other.finish, other.loans)
        );
    }
    assert!(
        orders.len() >= 300,
        "only {} distinct daily paths",
        orders.len()
    );
    assert!(
        cheaper >= 60,
        "only {cheaper} days reward comparing premiums"
    );
    assert_eq!(strikes[Level::Futures.title()].len(), 3);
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
        [1, 3, 2, 3]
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
fn lender_misses_show_the_gap_and_the_direction_to_retry() {
    let miss = |desk: Desk, i| desk.play(i).unwrap().miss.unwrap();
    assert_eq!(
        miss(Desk::Storm, 1),
        "You lost $1,500, which is $800 too much. Choose a higher price."
    );
    for i in [3, 4] {
        assert_eq!(
            miss(Desk::Storm, i),
            "You lost nothing. The goal is a $700 loss. Choose a lower price."
        );
    }
    assert!(miss(Desk::Surplus, 0).contains("$900 including interest. Choose a higher price."));
    assert_eq!(
        miss(Desk::Surplus, 4),
        "The sale brought $900 more than you were owed. Choose a lower price."
    );
    assert_eq!(
        miss(Desk::Credit, 1),
        "The sale brought $4,500. This loan owes $8,516.30. Choose a loan the sale can repay."
    );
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

#[test]
fn campaign_bells_can_land_in_all_four_combinations() {
    let high = |level, day| {
        let Finish::Bell { high, actual, .. } = tape(level, day).finish else {
            panic!()
        };
        actual == high
    };
    let draws: BTreeSet<_> = (2461400..2461765)
        .map(|d| (high(Level::Futures, d), high(Level::Bell, d)))
        .collect();
    assert_eq!(draws.len(), 4);
}

#[test]
fn closing_bell_separates_today_from_the_final_payment() {
    let t = tape(Level::Bell, 1);
    for (i, (cash, paid)) in [(629342, 0), (626546, 150), (600000, 600)]
        .into_iter()
        .enumerate()
    {
        let loan = t.loans[i];
        assert_eq!(loan.cash(), Money::cents(cash));
        assert_eq!(loan.payout(159), Money::dollars(paid));
        for b in [5, 6] {
            let result = t.play(i, &[Swap { a: 4, b }]).unwrap();
            assert!(result.sale.is_none());
            assert_eq!(result.miss.is_none(), i == 1);
            if i == 1 {
                assert_eq!(result.scoring_cost.to_string(), "-$28.38")
            }
        }
    }
}

#[test]
fn third_hints_solve_every_board_and_a_year_of_variable_goals() {
    for board in LEVELS
        .into_iter()
        .chain([Level::Practice])
        .map(|l| l.board(0))
        .chain((2461400..2461765).map(daily))
    {
        if let Puzzle::Path(t) = &board.puzzle
            && let Some(Outlook::Bell { low, .. }) = t.outlook()
        {
            let (cash, pay) = t.limits();
            if let Some(c) = cash {
                assert!(t.loans.iter().any(|l| l.cash() < c))
            }
            if let Some(p) = pay {
                assert!(t.loans.iter().any(|l| l.payout(low) < p))
            }
        }
        let mut r = Round::new(board);
        for _ in 0..2 {
            for _ in 0..3 {
                r.act(Action::Hint);
            }
            assert!(!r.hint().is_empty());
            for action in r.suggested() {
                assert!(r.act(action))
            }
            assert!(r.act(Action::Confirm));
            if matches!(r.phase, Phase::Result(_)) {
                break;
            }
            assert_eq!(r.step_hint, 0)
        }
        assert_eq!(
            r.score(),
            Some(if r.board.level == Level::Practice {
                0
            } else {
                2
            })
        );
    }
}

#[test]
fn hints_follow_every_first_swap_on_the_campaign_and_two_years_of_dailies() {
    use Action::*;
    // 25 Dec 2026 through 23 Dec 2028, including 16 Jan 2027 (2461422).
    let boards = LEVELS
        .into_iter()
        .chain([Level::Practice])
        .map(|l| l.board(0))
        .chain((2461400..2462130).map(daily));
    for board in boards {
        let Puzzle::Path(t) = &board.puzzle else {
            continue;
        };
        let best = t.solutions().min_by_key(|s| s.efficiency).unwrap();
        let start = || {
            let mut r = Round::new(board.clone());
            if t.loans.len() > 1 {
                assert!(r.act(Pick(best.offer)) && r.act(Confirm));
            }
            r
        };
        let check_tradeoff = |r: &mut Round| {
            assert!(r.act(Hint));
            let text = r.hint();
            let Phase::Arrange(p) = &r.phase else {
                unreachable!()
            };
            let week = t.play(p.offer, &p.swaps).unwrap();
            for (i, c) in week.candles.iter().enumerate() {
                if text.contains(&format!("loss on day {}", i + 1)) {
                    assert!(c.card.change < 0, "{text}");
                }
                if text.contains(&format!("gain on day {}", i + 1)) {
                    assert!(c.card.change > 0, "{text}");
                }
            }
            if text.contains("while the price is higher") {
                let [Pick(a), Pick(b)] = r.suggested()[..] else {
                    panic!("{text}")
                };
                assert!(week.candles[a].open > week.candles[b].open, "{text}");
            }
        };
        let mut initial = start();
        initial.act(Hint);
        check_tradeoff(&mut initial);
        for a in 0..t.cards.len() {
            for b in a + 1..t.cards.len() {
                let mut r = start();
                assert!(r.act(Pick(a)) && r.act(Pick(b)));
                let week = t.play(best.offer, &[Swap { a, b }]).unwrap();
                let day = week.critical_day();
                r.act(Hint);
                let first = r.hint();
                assert!(
                    first.contains(&format!(
                        "Day {} dips to ${}",
                        day + 1,
                        week.candles[day].low
                    )),
                    "{first}"
                );
                check_tradeoff(&mut r);
                r.act(Hint);
                let last = r.hint();
                // Follow the displayed instructions independently of suggested().
                // In particular, a missing undo or a one-based day error must fail.
                for phrase in last.trim_end_matches('.').to_lowercase().split(", then ") {
                    let words = phrase.split_whitespace().collect::<Vec<_>>();
                    match words.as_slice() {
                        ["press", "u"] => assert!(r.act(Undo), "{last}"),
                        ["swap", "days", a, "and", b] => {
                            for day in [a, b] {
                                assert!(r.act(Pick(day.parse::<usize>().unwrap() - 1)), "{last}");
                            }
                        }
                        ["press", "enter"] => assert_eq!(last, "Press Enter."),
                        _ => panic!("Unclear hint: {last}"),
                    }
                }
                assert!(r.act(Confirm), "{last}");
                assert!(r.score().is_some(), "{:?} {a} {b} {last}", board.level);
                let Phase::Result(receipt) = &r.phase else {
                    unreachable!()
                };
                assert!(receipt.efficient(), "{last}");
            }
        }
    }
}

#[test]
fn hint_three_preserves_useful_picks_and_counts_every_required_undo() {
    use Action::*;
    for (level, input, expected) in [
        (
            Level::Gap,
            vec![Pick(0), Pick(1)],
            "Press U, then swap days 1 and 4.",
        ),
        (Level::Gap, vec![Pick(3)], "Pick day 1."),
        (Level::Double, vec![Pick(5), Pick(0)], "Swap days 3 and 7."),
        (
            Level::Double,
            vec![Pick(0), Pick(5), Pick(6)],
            "Pick day 3.",
        ),
        (
            Level::Double,
            vec![Pick(0), Pick(1), Pick(2), Pick(3)],
            "Press U twice, then swap days 1 and 6, then swap days 3 and 7.",
        ),
        (
            Level::Double,
            vec![Pick(0), Pick(1), Pick(2)],
            "Press U twice, then swap days 1 and 6, then swap days 3 and 7.",
        ),
    ] {
        let mut r = Round::new(level.board(0));
        for key in input.into_iter().chain([Hint; 3]) {
            assert!(r.act(key));
        }
        assert_eq!(r.hint(), expected);
        for key in r.suggested() {
            assert!(r.act(key));
        }
        assert!(r.act(Confirm) && r.score().is_some());
    }
}

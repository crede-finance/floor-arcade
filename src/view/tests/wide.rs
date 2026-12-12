//! Layout and keyboard contracts shared by the wide desks, guide and replay.
use super::*;
use crate::app::Key::{Down, Up};

fn play(level: Level) -> App {
    let mut app = fresh();
    app.wide_terminal = true;
    app.start(level, false);
    app
}

fn wide(app: &App) -> String {
    text_rows(app, WIDE, 32).join("\n")
}

/// The intermediate heights matter. Captions, spacers and rules each turn
/// on at a different height. Even a single excess row enables scrolling.
fn check_panels(app: &App) {
    for width in [WIDE, WIDE + 1, 152] {
        for height in 24..=32 {
            let frame = screen(app, width, height, Demo::default());
            assert!(frame.rows.len() <= height - 5);
            assert!(frame.controls.chars().count() <= width);
            for row in frame.rows {
                let text = row.into_iter().map(|(_, s)| s).collect::<String>();
                let ascii = output::ascii(&text);
                assert!(ascii.is_ascii() && ascii.len() == text.chars().count());
                assert!(ascii.len() <= width, "{width} × {height} {text:?}");
            }
        }
    }
}

#[test]
fn the_desk_has_its_own_day_and_never_completes_a_pending_swap() {
    let mut app = play(Level::Gap);
    app.input(Char('v'));
    let bill = wide(&app);
    for value in [
        "DAY 2   /   WOULD SELL",
        "$157.59",
        "LOW $153",
        "CASH TODAY",
        "$6,265.46",
    ] {
        assert!(bill.contains(value), "{value}");
    }
    app.input(Up);
    assert!(wide(&app).contains("DAY 1   /   HELD"));
    app.input(Up);
    assert!(wide(&app).contains("DAY 7   /   AFTER SALE"));
    app.input(Down);
    assert!(wide(&app).contains("DAY 1   /   HELD"));
    app.input(Enter);
    app.input(Char('4'));
    let pending = wide(&app);
    app.input(Char('v'));
    assert!(wide(&app).contains("DAY 4   /   AFTER SALE"));
    app.input(Down);
    app.wide_terminal = false;
    app.input(Down);
    assert_eq!(app.scroll, 1);
    assert!(!content(&app).contains("AFTER SALE"));
    app.wide_terminal = true;
    assert!(wide(&app).contains("DAY 5   /   AFTER SALE"));
    app.input(Enter);
    assert_eq!(pending, wide(&app));
    assert_eq!((app.round.attempts, app.round.hints), (0, 0));
}

#[test]
fn the_guide_moves_only_the_wick_and_only_h_spends_a_hint() {
    let mut app = play(Level::Bounce);
    app.input(Char('4'));
    let draft = wide(&app);
    app.input(Char('?'));
    let crossing = wide(&app);
    app.input(Down);
    let held = wide(&app);
    for marker in ["$180 OPEN", "SALE LINE", "◆ CLOSE $185"] {
        let y = |s: &str| s.lines().position(|row| row.contains(marker)).unwrap();
        assert_eq!(y(&crossing), y(&held));
    }
    assert!(crossing.contains("LOW $155") && crossing.contains("┄X┄"));
    assert!(held.contains("LOW $160") && !held.contains("┄X┄"));
    app.input(Up);
    assert_eq!(crossing, wide(&app));
    app.input(Enter);
    assert_eq!(draft, wide(&app));
    assert_eq!(app.round.hints, 0);
    app.input(Char('?'));
    for n in 1..=3 {
        app.input(Char('h'));
        assert!(wide(&app).contains(&format!("CLUE {n} OF 3")));
        assert_eq!(app.round.hints, n);
    }
    app.input(Char('v'));
    app.input(Char('?'));
    app.input(Enter);
    assert_eq!(app.inspect, Some(3));
    assert_eq!((app.round.attempts, app.round.hints), (0, 3));
}

#[test]
fn both_quotes_and_replays_hide_the_chosen_bell_until_it_rings() {
    for level in [Level::Futures, Level::Bell] {
        let [mut low, mut high] = [0, 1].map(|seed| {
            let mut app = play(level);
            app.round = Round::new(level.board(seed));
            app
        });
        for key in [
            Char('2'),
            Char('v'),
            Char('?'),
            Enter,
            Enter,
            Char('1'),
            Char('3'),
            Char('v'),
            Enter,
        ] {
            low.input(key);
            high.input(key);
            assert_eq!(wide(&low), wide(&high));
        }
        for app in [&mut low, &mut high] {
            app.input(Enter);
        }
        for count in 1..=8 {
            low.reveal = Some(count);
            high.reveal = Some(count);
            let frame = wide(&low);
            assert_eq!(frame == wide(&high), count < 8);
            assert!(frame.contains("MODEL MARGIN") && frame.contains("FLOOR LOAN"));
            assert_eq!(frame.matches("<*>").count(), if count < 8 { 0 } else { 2 });
            if count == 7 {
                assert!(frame.contains("AWAITING THE BELL"));
                assert_eq!(frame.matches('?').count(), 5);
                assert!(!frame.contains("Put paid"));
            }
            check_panels(&low);
        }
        low.reveal = None;
        low.input(Char('v'));
        let desk = wide(&low);
        assert!(desk.contains("AFTER REPLAY") && desk.contains("FLOOR FINANCING COST"));
    }
}

#[test]
fn the_receipt_explains_the_submitted_choice_and_keeps_losses_separate() {
    for (level, choice, facts) in [
        (
            Level::Storm,
            '3',
            &[
                "PUZZLE SOLVED!",
                "$4,800",
                "$3,000",
                "$7,800",
                "$700",
                "$16.30",
            ][..],
        ),
        (
            Level::Storm,
            '1',
            &["STILL LISTED", "Vault receipts", "None booked"],
        ),
        (
            Level::BuyBack,
            '1',
            &["REPAID IN GRACE", "$8,516.30", "$5,516.30"],
        ),
        (Level::BuyBack, '2', &["Rival paid", "0 / 100"]),
        (
            Level::BuyBack,
            '4',
            &["TOKENS BOUGHT BACK", "100 / 100", "Saved against repayment"],
        ),
        (
            Level::Credit,
            '1',
            &["40 available", "60 missing", "PRINCIPAL ADVANCED"],
        ),
        (
            Level::Credit,
            '2',
            &[
                "$4,000",
                "IF THE PUT PAYS LATER",
                "PRINCIPAL STILL LOST",
                "$1,000",
            ],
        ),
        (
            Level::Headroom,
            '1',
            &["CASH TODAY", "$7,994.54", "TOKEN PRICE   $88", "$80.46"],
        ),
    ] {
        let mut app = play(level);
        app.input(Char(choice));
        app.input(Enter);
        let receipt = wide(&app);
        for fact in facts {
            assert!(receipt.contains(fact), "{level:?} lacks {fact}");
        }
        app.input(Char('v'));
        assert!(wide(&app).contains("LOAN DESK"));
        app.input(Enter);
        assert_eq!(receipt, wide(&app));
    }
}

#[test]
fn completion_card_and_quit_keep_the_round_intact() {
    let mut app = play(Level::Bounce);
    app.input(Char('4'));
    let before = wide(&app);
    app.input(Char('q'));
    let paused = wide(&app);
    assert!(paused.contains("LEAVE THE ARCADE?") && paused.contains("PICKED"));
    app.input(Char('n'));
    assert_eq!(wide(&app), before);
    app.input(Char('d'));
    solve(&mut app);
    let daily = wide(&app);
    assert!(matches!(app.input(Char('c')), Effect::Print));
    let card = wide(&app);
    assert!(card.contains("Daily challenge  /  3/3 stars"));
    assert!(card.contains("wick-shift --daily --date 2026-12-15"));
    assert!(!card.contains('$'));
    app.input(Enter);
    assert_eq!(daily, wide(&app));
    app.progress.campaign = [3; 12];
    app.page = Page::Complete;
    let summary = wide(&app);
    for fact in [
        "36 / 36 STARS",
        "24 / 24",
        "6 / 6",
        "SAVE MARGIN",
        "INSIDE FLOOR",
        FLOOR,
        ARCADE,
    ] {
        assert!(summary.contains(fact), "{fact}");
    }
    check_panels(&app);
}

#[test]
fn all_illustrations_and_receipts_fit_short_wide_terminals() {
    for level in std::iter::once(Level::Practice).chain(LEVELS) {
        let mut app = play(level);
        for key in [Char('?'), Char('h'), Char('h'), Char('h'), Char('v')] {
            app.input(key);
            check_panels(&app);
        }
        app.input(Enter);
        match &app.round.board.puzzle {
            Puzzle::Decision(desk) => {
                for i in 0..desk.choices().len() {
                    app.start(level, false);
                    app.input(Char(char::from(b'1' + i as u8)));
                    check_panels(&app);
                    for key in [Char('v'), Enter, Enter, Char('v')] {
                        app.input(key);
                        check_panels(&app);
                    }
                }
            }
            Puzzle::Path(tape) => {
                if tape.loans.len() > 1 {
                    app.input(Enter);
                }
                app.input(Char('v'));
                for _ in 0..if level == Level::Practice { 3 } else { 7 } {
                    app.input(Down);
                    check_panels(&app);
                }
                app.input(Enter);
                app.input(Char('q'));
                check_panels(&app);
            }
        }
    }
}

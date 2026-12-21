use super::*;
use crate::{
    app::{Effect, Key::*},
    progress::Progress,
};
use floor_engine::{LEVELS, Round};
use time::macros::date;

use floor_engine::{Level, Phase, Puzzle};

fn fresh() -> App {
    App::new(date!(2026 - 12 - 15), Progress::default(), true)
}

fn text_rows(app: &App, w: usize, h: usize) -> Vec<String> {
    screen(app, w, h)
        .rows
        .iter()
        .map(|r| r.iter().map(|(_, s)| s.as_str()).collect())
        .collect()
}
fn content(app: &App) -> String {
    text_rows(app, 90, 35).join("\n")
}

fn check_layout(app: &App) {
    for (width, height) in [
        (62, 24),
        (62, 25),
        (62, 28),
        (62, 29),
        (62, 30),
        (62, 32),
        (76, 24),
        (74, 31),
        (75, 32),
        (76, 32),
        (78, 28),
        (100, 38),
        (111, 32),
        (112, 24),
        (113, 32),
        (156, 53),
    ] {
        let s = screen(app, width, height);
        crate::assert_game_copy(app.displayed_role(), &s.rows);
        if app.overlay != Some(Overlay::Help) {
            let text = s
                .rows
                .iter()
                .flatten()
                .map(|(_, x)| x.as_str())
                .chain([s.controls.as_str()])
                .collect::<Vec<_>>()
                .join(" ");
            crate::assert_plain_words(&text.split_whitespace().collect::<Vec<_>>().join(" "));
        }
        assert!(s.controls.chars().count() <= width);
        for row in &s.rows {
            let text = row.iter().map(|(_, s)| s.as_str()).collect::<String>();
            assert!(
                output::ascii(&text).is_ascii()
                    && text.chars().count() <= width
                    && output::ascii(&text).len() == text.chars().count(),
                "{width} cols, {text:?}"
            );
        }
        if app.overlay.is_none() {
            assert!(
                s.rows.len() <= height - 5,
                "{:?} at {}x{} needs {} rows\n{}",
                app.round.board.level,
                width,
                height,
                s.rows.len(),
                text_rows(app, width, height).join("\n")
            );
        }
    }
}

fn solve(app: &mut App) {
    let pick = |i: usize| Char(char::from(b'1' + i as u8));
    match &app.round.board.puzzle {
        Puzzle::Path(tape) => {
            let s = tape.solutions().min_by_key(|s| s.efficiency).unwrap();
            if tape.loans.len() > 1 {
                app.input(pick(s.offer));
                app.input(Enter);
            }
            check_layout(app);
            for swap in std::iter::once(s.first).chain(s.second) {
                app.input(pick(swap.a));
                app.input(pick(swap.b));
            }
        }
        Puzzle::Decision(desk) => {
            let i = desk
                .available_choices()
                .into_iter()
                .find(|&i| desk.play(i).unwrap().efficient)
                .unwrap();
            app.input(pick(i));
        }
    }
    app.input(Enter);
    assert!(app.round.score().is_some());
}

#[test]
fn swap_motifs_follow_real_edits_only() {
    use crate::sound::Cue;
    let mut app = fresh();
    app.start(Level::Bounce, false);
    assert!(matches!(app.input(Char('1')), Effect::Play(Cue::Tap)));
    assert!(matches!(app.input(Back), Effect::Play(Cue::Tap)));
    app.input(Char('1'));
    assert!(matches!(app.input(Char('1')), Effect::Play(Cue::Tap)));
    app.input(Char('1'));
    assert!(matches!(app.input(Char('2')), Effect::Play(Cue::Swap)));
    assert!(matches!(app.input(Char('3')), Effect::None));
    assert!(matches!(app.input(Char('u')), Effect::Play(Cue::Undo)));
    app.input(Char(' '));
    app.input(Right);
    assert!(matches!(app.input(Char(' ')), Effect::Play(Cue::Swap)));
    assert!(matches!(app.input(Back), Effect::Play(Cue::Undo)));
    assert_eq!(app.round.attempts, 0);
}

#[test]
fn stars_stay_hidden_through_replay_and_new_records_require_improvement() {
    use floor_arcade::{
        feedback::{Animation, Scene},
        sound::Cue,
    };
    use std::time::{Duration, Instant};
    let mut app = fresh();
    app.progress.campaign = [2; 12];
    app.progress.campaign[0] = 0;
    app.start(Level::Bounce, false);
    solve(&mut app);
    assert!(app.award.record && app.award.complete);
    assert!(matches!(
        app.result_cue(),
        Effect::Play(Cue::Stars {
            count: 3,
            complete: true
        })
    ));
    let mut clock = Animation::default();
    let now = Instant::now();
    app.reveal = Some(1);
    assert!(matches!(app.scene(), Scene::Quiet));
    for width in [62, 112] {
        assert!(!text_rows(&app, width, 24).join("\n").contains("NEW RECORD"));
    }
    app.reveal = None;
    for ms in [0, 165, 330, 610, 2500] {
        app.lights = clock.frame(app.scene(), now + Duration::from_millis(ms), false);
        check_layout(&app);
        let text = content(&app);
        assert_eq!(text.contains("NEW RECORD"), ms == 330 || ms == 610);
        assert_eq!(text.contains("ALL CLEAR"), ms == 2500);
        assert_eq!(app.progress.total(), 25);
    }
    app.start(Level::Bounce, false);
    solve(&mut app);
    assert!(!app.award.record && !app.award.complete);
    app.start(Level::Practice, false);
    solve(&mut app);
    assert_eq!(app.award, Default::default());
    app.start(Level::Futures, true);
    solve(&mut app);
    assert!(app.award.record && !app.award.complete);
    assert_eq!(app.progress.total(), 25);
}

#[test]
fn daily_attempts_survive_navigation_save_and_success() {
    let mut app = fresh();
    app.start(Level::Futures, true);
    let Puzzle::Path(tape) = &app.round.board.puzzle else {
        panic!()
    };
    let miss = (0..6)
        .flat_map(|a| (a + 1..7).map(move |b| floor_engine::Swap { a, b }))
        .find(|&s| tape.play(1, &[s]).unwrap().miss.is_some())
        .unwrap();
    for key in [
        Char('2'),
        Enter,
        Char((b'1' + miss.a as u8) as char),
        Char((b'1' + miss.b as u8) as char),
        Enter,
    ] {
        app.input(key);
    }
    assert!(app.card().contains("Daily challenge  /  Miss"));
    app.start(Level::Futures, true);
    assert_eq!(app.round.attempts, 1);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("progress.json");
    app.progress.save(&file).unwrap();
    let mut resumed = App::new(app.day, Progress::load(&file).unwrap(), true);
    resumed.start(Level::Futures, true);
    solve(&mut resumed);
    assert_eq!(resumed.round.score(), Some(2));
    resumed.input(Char('r'));
    assert_eq!(resumed.round.attempts, 2);
    resumed.day = resumed.day.next_day().unwrap();
    resumed.start(Level::Futures, true);
    assert_eq!(resumed.round.attempts, 0);
}

#[test]
fn all_roles_and_steps_fit_and_hints_leave_the_board_visible() {
    for board in LEVELS
        .into_iter()
        .chain([Level::Practice])
        .map(|l| l.board(0))
        .chain((0..8).map(floor_engine::daily))
    {
        let mut app = fresh();
        app.start(board.level, false);
        app.round = Round::new(board);
        let step = matches!(app.round.board.level, Level::Bell | Level::Futures);
        for n in 1..=2 {
            check_layout(&app);
            if step {
                assert!(content(&app).contains(&format!("STEP {n} OF 3")))
            }
            for overlay in [Overlay::Help, Overlay::Bill, Overlay::Card, Overlay::Quit] {
                app.overlay = Some(overlay);
                check_layout(&app);
                app.input(Escape);
            }
            for i in 1..=3 {
                app.input(Char('h'));
                check_layout(&app);
                let text = text_rows(&app, 62, 24).join("\n");
                assert!(text.contains(&format!("HINT {i}")) && app.overlay.is_none());
                assert!(
                    text.contains(if matches!(app.round.phase, Phase::Arrange(_)) {
                        "DAY"
                    } else {
                        "GOAL"
                    })
                );
            }
            for key in app.round.suggested() {
                let floor_engine::Action::Pick(i) = key else {
                    panic!()
                };
                app.input(Char((b'1' + i as u8) as char));
                check_layout(&app)
            }
            app.input(Enter);
            if matches!(app.round.phase, Phase::Result(_)) {
                break;
            }
        }
        assert!(app.round.score().is_some());
        check_layout(&app);
        app.input(Char('v'));
        assert!(app.overlay == Some(Overlay::Bill));
        check_layout(&app);
        app.input(Escape);
        if step {
            for width in [62, 76, 111, 112, 124] {
                let result = text_rows(&app, width, 24).join("\n");
                assert!(
                    result.contains("STEP 3 OF 3")
                        && result.contains("Average")
                        && result.contains("put strike")
                );
                assert_eq!(result.matches("SALE LINE").count(), 1);
            }
        }
    }
}

#[test]
fn trader_sees_the_borrowers_week_and_recovery_only() {
    let mut app = fresh();
    app.start(Level::Bounce, false);
    for key in [None, Some(Char('1')), Some(Char('5')), Some(Enter)] {
        if let Some(key) = key {
            app.input(key);
        }
        for width in [62, 76, 111, 112, 124] {
            for bill in [false, true] {
                app.overlay = bill.then_some(Overlay::Bill);
                let text = text_rows(&app, width, 24).join("\n");
                for phrase in [
                    "put",
                    "floor loan",
                    "interest",
                    "repay",
                    "cash today",
                    "your tokens",
                ] {
                    assert!(!text.to_lowercase().contains(phrase), "{text}");
                }
                assert!(text.contains("SALE LINE"));
                if bill {
                    assert!(text.contains("LOWEST"));
                } else if app.round.score().is_some() {
                    assert!(text.contains("Ordinary loan sold on day 4 at $157.67"));
                    assert!(text.contains("rose to $190") && text.contains("borrower missed"));
                } else {
                    assert!(text.contains("borrower's tokens"));
                }
            }
        }
        app.overlay = None;
    }
    assert_eq!(app.round.score(), Some(3));
    for tick in 0..=7 {
        app.reveal = Some(tick);
        assert!(!content(&app).to_lowercase().contains("put"));
    }
}

#[test]
fn offer_screens_keep_the_financial_figures_to_fifteen() {
    let mut app = fresh();
    for level in [Level::Headroom, Level::Squeeze, Level::Futures, Level::Bell] {
        app.start(level, false);
        for key in ['1', '2', '3'] {
            app.input(Char(key));
            for (width, height) in [(62, 24), (124, 40)] {
                crate::assert_price_count(&screen(&app, width, height).rows);
            }
        }
    }
}

#[test]
fn costs_and_gains_are_named_in_both_bills() {
    let mut app = fresh();
    app.start(Level::Headroom, false);
    for key in [Char('2'), Enter, Char('v')] {
        app.input(key);
    }
    for width in [62, 76, 112, 124] {
        let bill = text_rows(&app, width, 32).join(" ");
        assert!(bill.contains("You end $58.63 ahead"), "{bill}");
    }
    app.day = date!(2026 - 12 - 23);
    app.start(Level::Futures, true);
    app.input(Char('h'));
    app.input(Char('h'));
    assert_eq!(
        app.round.hint(),
        "On average the $162 put costs you $1.47, the $171 put $75.15."
    );
}

#[test]
fn hints_fit_beside_an_inspected_day_or_an_unfinished_swap() {
    for level in [
        Level::Practice,
        Level::Gap,
        Level::Double,
        Level::Squeeze,
        Level::House,
        Level::Futures,
        Level::Bell,
    ] {
        let mut app = fresh();
        app.start(level, false);
        if matches!(app.round.phase, Phase::Choose(_)) {
            app.input(Char('2'));
            app.input(Enter);
        }
        for key in [Char('1'), Char('2'), Char('6'), Right] {
            app.input(key);
            for n in 1..=3 {
                app.round.step_hint = n;
                check_layout(&app);
            }
        }
    }
}

#[test]
fn enter_repeats_a_failed_goal_without_spending_an_attempt_or_hint() {
    let mut app = fresh();
    let mut blocked_first = 0;
    app.day = date!(2026 - 12 - 24);
    for day in 0..=730 {
        app.start(Level::Bell, day > 0);
        assert!(matches!(app.round.phase, Phase::Choose(0)));
        let Puzzle::Path(tape) = &app.round.board.puzzle else {
            unreachable!()
        };
        let offers = tape
            .loans
            .iter()
            .map(|&l| tape.offer_miss(l))
            .collect::<Vec<_>>();
        for (i, reason) in offers.into_iter().enumerate() {
            let Some(reason) = reason else { continue };
            app.input(Char((b'1' + i as u8) as char));
            let before = app.progress.runs.clone();
            for _ in 0..2 {
                assert!(matches!(app.input(Enter), Effect::None));
                assert!(matches!(app.round.phase, Phase::Choose(j) if j == i));
                assert_eq!(
                    (
                        app.round.attempts,
                        app.round.hints,
                        app.round.step_hint,
                        app.round.score()
                    ),
                    (0, 0, 0, None)
                );
                assert_eq!(app.progress.runs, before);
                assert_eq!(app.notice.as_deref(), Some(reason.as_str()));
                assert!(reason.chars().count() <= 62, "{reason}");
            }
            if i == 0 && day > 0 {
                blocked_first += 1;
            }
        }
        app.day = app.day.next_day().unwrap();
    }
    assert_eq!(blocked_first, 365);
    for level in [Level::Squeeze, Level::House] {
        for i in 0..3 {
            app.start(level, false);
            app.input(Char((b'1' + i as u8) as char));
            app.input(Enter);
            assert!(matches!(&app.round.phase, Phase::Arrange(p) if p.offer == i));
        }
    }
}

#[test]
fn no_draw_leaks_before_final_tick_and_inspection_is_free() {
    for l in [Level::Futures, Level::Bell] {
        let mut a = fresh();
        let mut b = fresh();
        for (seed, app) in [&mut a, &mut b].into_iter().enumerate() {
            app.start(l, false);
            app.round = Round::new(l.board(seed as u32));
        }
        for k in [
            Char('2'),
            Char('h'),
            Enter,
            Right,
            Char('1'),
            Char('v'),
            Escape,
            Char('u'),
            Char('1'),
            Char('2'),
            Enter,
        ] {
            for w in [62, 111, 112, 124] {
                assert_eq!(text_rows(&a, w, 24), text_rows(&b, w, 24))
            }
            a.input(k);
            b.input(k);
        }
        for n in 0..=7 {
            a.reveal = Some(n);
            b.reveal = Some(n);
            check_layout(&a);
            assert_eq!(content(&a), content(&b))
        }
        a.reveal = None;
        b.reveal = None;
        assert_ne!(content(&a), content(&b));
        assert_eq!((a.round.attempts, a.round.hints), (1, 1));
    }
}

#[test]
fn every_choice_and_miss_fits_and_disabled_rows_remain_visible() {
    for l in LEVELS.into_iter().chain([Level::Practice]) {
        let mut app = fresh();
        app.start(l, false);
        let puzzle = &app.round.board.puzzle;
        let n = match puzzle {
            Puzzle::Decision(d) => d.choices().len(),
            Puzzle::Path(t) => t.loans.len(),
        };
        let enabled = puzzle.available_choices();
        let mut results = 0;
        for i in 0..n {
            app.start(l, false);
            if matches!(app.round.phase, Phase::Choose(_)) {
                app.input(Char((b'1' + i as u8) as char));
            }
            if !enabled.contains(&i) {
                assert!(content(&app).contains('×'));
                assert!(!matches!(app.round.phase,Phase::Choose(j) if j==i));
                continue;
            }
            check_layout(&app);
            if matches!(app.round.phase, Phase::Choose(_)) {
                app.input(Enter);
                if let Phase::Choose(j) = app.round.phase {
                    let Puzzle::Path(t) = &app.round.board.puzzle else {
                        panic!()
                    };
                    assert!(t.offer_miss(t.loans[j]).is_some());
                    continue;
                }
            }
            if matches!(app.round.phase, Phase::Arrange(_)) {
                let Puzzle::Path(t) = &app.round.board.puzzle else {
                    unreachable!()
                };
                let pair = (0..t.cards.len())
                    .flat_map(|a| (a + 1..t.cards.len()).map(move |b| floor_engine::Swap { a, b }))
                    .find(|&pair| t.play(i, &[pair]).unwrap().miss.is_some())
                    .unwrap();
                app.input(Char((b'1' + pair.a as u8) as char));
                app.input(Char((b'1' + pair.b as u8) as char));
                app.input(Enter);
                assert!(app.round.score().is_none());
            }
            assert!(matches!(app.round.phase, Phase::Result(_)), "{l:?} row {i}");
            results += 1;
            check_layout(&app);
            app.input(Char('v'));
            check_layout(&app);
        }
        assert!(results > 0, "Never reached a result on {l:?}");
    }
}

#[test]
fn retry_targets_the_failed_step_and_preserves_a_valid_put() {
    for offer in ['1', '2', '3'] {
        let mut app = fresh();
        app.start(Level::Bell, false);
        for key in [Char(offer), Enter] {
            app.input(key);
        }
        if offer == '2' {
            for key in [Char('1'), Char('2'), Enter] {
                app.input(key);
            }
            assert!(matches!(app.round.phase, Phase::Result(_)));
        }
        assert!(app.round.score().is_none());
        app.input(Char('r'));
        assert_eq!(
            matches!(app.round.phase,Phase::Arrange(ref p) if p.offer==1),
            offer == '2'
        );
    }
}

#[test]
fn final_marker_stays_on_the_right_side_of_both_lines_at_every_chart_height() {
    use floor_engine::{Finish, Money};
    for board in [Level::Futures.board(0), Level::Bell.board(0)]
        .into_iter()
        .chain((2461400..2461765).map(floor_engine::daily))
    {
        let Puzzle::Path(mut t) = board.puzzle else {
            unreachable!()
        };
        let Finish::Bell { low, high, .. } = t.finish else {
            unreachable!()
        };
        for i in 0..t.loans.len() {
            for price in [low, high] {
                t.finish = Finish::Bell {
                    low,
                    high,
                    actual: price,
                };
                let replay = t.play(i, &[]).unwrap();
                // Compact and wide result charts clamp their heights to 5..=12 and 5..=15.
                for h in 5..=15 {
                    let scale = plot::Scale::new(&replay, Some((low, high)), h, true);
                    let line = replay.candles.last().unwrap().line;
                    let sale = scale.sale;
                    let chart = plot::Plot {
                        replay: &replay,
                        columns: plot::Columns::new(62, replay.candles.len() + 1),
                        scale,
                        visible: usize::MAX,
                    }
                    .candles();
                    let y = |symbol: &str| {
                        chart
                            .iter()
                            .position(|row| row.iter().any(|(_, s)| s.contains(symbol)))
                            .unwrap()
                    };
                    let row = y("<*>");
                    let put = y("PUT $");
                    assert_eq!(row.cmp(&put), replay.loan.strike.cmp(&price));
                    assert_eq!(row.cmp(&sale), line.cmp(&Money::dollars(price)));
                    assert_eq!(sale, y("SALE LINE"));
                    assert_eq!(put, y("═"));
                }
            }
        }
    }
}

#[test]
fn two_futures_shows_a_paying_put_even_on_a_short_screen() {
    let mut app = fresh();
    app.start(Level::Futures, false);
    app.round = Round::new(Level::Futures.board(0));
    for key in [Char('3'), Enter, Char('2'), Char('5'), Enter] {
        app.input(key);
    }
    for (width, height) in [
        (62, 24),
        (76, 24),
        (76, 32),
        (111, 24),
        (112, 24),
        (124, 40),
    ] {
        let rows = text_rows(&app, width, height);
        let y = |symbol: &str| rows.iter().position(|row| row.contains(symbol)).unwrap();
        assert!(
            y("PUT $171") < y("<*>") && y("<*>") < y("SALE LINE"),
            "{}",
            rows.join("\n")
        );
        assert!(rows.len() <= height - 5);
    }
    app.input(Char('v'));
    let bill = text_rows(&app, 76, 32).join(" ");
    assert!(
        bill.contains("$6,300") && bill.contains("= you end $518.46 ahead."),
        "{bill}"
    );
}

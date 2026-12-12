use super::*;
use crate::{
    app::{Effect, Key::*},
    progress::Progress,
};
use floor_engine::{LEVELS, Round};
use time::macros::date;

mod cabinet;
mod wide;

fn fresh() -> App {
    App::new(date!(2026 - 12 - 15), Progress::default(), true)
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
        let s = screen(app, width, height, Demo::default());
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
                "{:?} at {}x{} needs {} rows",
                app.round.board.level,
                width,
                height,
                s.rows.len()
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
            let i = (0..desk.choices().len())
                .find(|&i| desk.play(i).unwrap().efficient)
                .unwrap();
            app.input(pick(i));
        }
    }
    app.input(Enter);
    assert!(app.round.score().is_some());
}

#[test]
fn complete_campaign_with_keyboard_and_check_every_screen() {
    let mut app = fresh();
    check_layout(&app);
    app.input(Char('b'));
    check_layout(&app);
    app.input(Char('p'));
    for level in std::iter::once(Level::Practice).chain(LEVELS) {
        assert_eq!(app.round.board.level, level);
        check_layout(&app);
        for dialog in [Overlay::Help, Overlay::Bill, Overlay::Card, Overlay::Quit] {
            app.overlay = Some(dialog);
            check_layout(&app);
            app.overlay = None;
        }
        solve(&mut app);
        check_layout(&app);
        if matches!(app.round.board.puzzle, Puzzle::Path(_)) {
            assert!(content(&app).contains("same bill in any order"));
        }
        assert!(content(&app).contains("SOLVED!"));
        app.input(Enter);
    }
    assert!(app.page == Page::Complete);
    check_layout(&app);
    assert_eq!(app.progress.total(), 36);
    assert!(content(&app).contains(FLOOR));
}

#[test]
fn cards_and_quit_are_non_destructive_and_daily_scores_are_separate() {
    let mut app = fresh();
    app.input(Char('d'));
    solve(&mut app);
    assert_eq!(app.progress.total(), 0);
    assert_eq!(app.progress.daily["2026-12-15"], 3);
    assert!(matches!(app.input(Char('c')), Effect::Print));
    assert!(content(&app).contains("wick-shift --daily --date 2026-12-15"));
    app.input(Enter);
    app.input(Char('q'));
    app.input(Char('n'));
    assert_eq!(app.round.score(), Some(3));
    app.input(Char('q'));
    assert!(matches!(app.input(Char('y')), Effect::Exit));
}

#[test]
fn first_board_is_light_and_bell_is_revealed_only_after_lock() {
    let mut app = fresh();
    app.start(Level::Bounce, false);
    let first = content(&app);
    assert!(!first.contains("Premium") && !first.contains("Financing cost"));
    app.start(Level::Squeeze, false);
    for overlay in [None, Some(Overlay::Bill), Some(Overlay::Help)] {
        app.overlay = overlay;
        assert!(!content(&app).contains("160"));
    }
    app.start(Level::Bell, false);
    let before = content(&app);
    app.start(Level::Bell, false);
    app.round = Round::new(Level::Bell.board(1));
    assert_eq!(before, content(&app));
    solve(&mut app);
    app.reveal = Some(7);
    assert!(!content(&app).contains("<*>"));
    app.reveal = Some(8);
    assert!(content(&app).contains("<*>"));
    app.reveal = None;
    assert!(content(&app).contains("BELL $170"));
}

#[test]
fn panels_keep_a_partial_swap_and_only_h_counts_as_a_hint() {
    let mut app = fresh();
    for key in [Enter, Char('1'), Char('?'), Char('v')] {
        app.input(key);
    }
    assert!(app.overlay == Some(Overlay::Bill));
    assert_eq!(app.round.hints, 0);
    app.input(Char('h'));
    assert!(app.overlay == Some(Overlay::Hint));
    assert_eq!(app.round.hints, 1);
    app.input(Enter);
    assert!(content(&app).contains("Day 1 picked"));
}

#[test]
fn filter_roles_and_retain_the_best_run_after_help() {
    let mut app = fresh();
    for key in [Char('b'), Tab] {
        app.input(key);
    }
    assert!(content(&app).contains("Thread the Gap"));
    assert!(!content(&app).contains("Steal the Bounce"));
    for key in [Tab, crate::app::Key::Down, Enter] {
        app.input(key);
    }
    assert_eq!(app.round.board.level, Level::Surplus);
    solve(&mut app);
    assert_eq!(app.round.score(), Some(3));
    app.input(Char('h'));
    assert_eq!(app.round.score(), Some(3));
    for key in [Enter, Char('r'), Char('h'), Enter] {
        app.input(key);
    }
    solve(&mut app);
    assert_eq!(app.round.score(), Some(2));
    assert_eq!(app.progress.campaign[7], 3);
}

#[test]
fn compact_views_survive_misses_hints_and_resize() {
    let mut app = fresh();
    for level in LEVELS.into_iter().chain([Level::Practice]) {
        app.start(level, false);
        if let Puzzle::Path(path) = &app.round.board.puzzle {
            if path.loans.len() > 1 {
                app.input(Enter);
            }
            app.input(Char('1'));
            app.input(Char('2'));
        }
        app.input(Enter);
        check_layout(&app);
        for _ in 0..3 {
            app.input(Char('h'));
            check_layout(&app);
        }
        for (cols, rows) in [(0, 0), (1, 1), (39, 10), (64, 24), (130, 40)] {
            let mut out = vec![];
            draw(&mut out, &app, &Sound::Off, Output::default(), cols, rows).unwrap();
            assert!(!out.is_empty());
        }
    }
}

#[test]
fn theme_switches_preserve_the_draft_and_never_reveal_the_bell() {
    let mut app = fresh();
    app.start(Level::Bell, false);
    app.input(crate::app::Key::Up);
    assert!(matches!(app.round.phase, Phase::Choose(2)));
    app.input(crate::app::Key::Down);
    assert!(matches!(app.round.phase, Phase::Choose(0)));
    let before = content(&app);
    let initial = app.theme;
    for _ in 0..5 {
        app.input(Char('t'));
        assert_eq!(before, content(&app));
        assert_eq!(app.theme, Some(app.progress.theme));
        assert_eq!(app.round.attempts, 0);
    }
    assert_eq!(initial, app.theme);
    for key in [Enter, Char('1'), Char('t')] {
        app.input(key);
    }
    assert!(content(&app).contains("Day 1 picked"));
    app.input(Char('2'));
    assert!(content(&app).contains("Swaps 1/2"));
    assert_eq!(app.round.attempts, 0);
}

#[test]
fn music_tracks_only_the_menu_and_never_overrides_master_mute() {
    let mut app = App::new(date!(2026 - 12 - 15), Progress::default(), false);
    assert!(app.menu_music());
    app.input(Char('j'));
    assert!(!app.menu_music() && app.progress.music_off && !app.muted);
    app.input(Char('s'));
    app.input(Char('j'));
    assert!(!app.menu_music() && app.muted && app.music);
    app.input(Char('s'));
    assert!(app.menu_music());
    app.input(crate::app::Key::Down);
    app.input(Enter);
    assert!(!app.menu_music() && app.round.board.level == Level::Bounce);
    app.input(Char('m'));
    assert!(app.menu_music());
    app.input(Char('q'));
    assert!(!app.menu_music());
}

#[test]
fn loan_comparison_and_auction_charts_use_the_resolved_amounts() {
    let mut app = fresh();
    app.start(Level::Bounce, false);
    assert!(!content(&app).contains("FLOOR LOAN"));
    for key in [Char('1'), Char('5'), Enter] {
        app.input(key);
    }
    let result = content(&app);
    for item in [
        "MODEL MARGIN",
        "FLOOR LOAN",
        "$1616.37",
        "$157.67",
        " X ",
        "░",
        "═",
    ] {
        assert!(result.contains(item), "{item}");
    }
    app.start(Level::Storm, false);
    app.input(Char('3'));
    assert!(content(&app).contains("Your limit  $48"));
    app.input(Enter);
    let receipt = content(&app);
    for amount in ["$3000", "$4800", "$7800", "$700", "$16.30"] {
        assert!(receipt.contains(amount), "{amount}");
    }
    assert!(receipt.contains("100 tokens x $48 each"));
    app.input(Char('r'));
    app.input(Enter);
    assert!(!content(&app).contains("RECOVERY AT SALE"));
    assert!(content(&app).contains("outstanding"));
}

#[test]
fn resize_reflows_the_same_sale_and_costs_at_120_columns() {
    let mut app = fresh();
    app.start(Level::Bounce, false);
    for key in [Char('1'), Char('5'), Enter] {
        app.input(key);
    }
    let stacked = text_rows(&app, 111, 32);
    assert!(
        stacked
            .iter()
            .any(|r| r.contains("MODEL MARGIN") && !r.contains("FLOOR LOAN"))
    );
    assert!(
        stacked
            .iter()
            .any(|r| r.contains("FLOOR LOAN") && !r.contains("MODEL MARGIN"))
    );
    let stacked_text = stacked.join("\n");

    // The terminal reserves four columns on each edge at these widths.
    for (width, height) in [(112, 24), (113, 32), (128, 33), (156, 53)] {
        let wide = text_rows(&app, width, height);
        assert!(
            wide.iter()
                .any(|r| r.contains("MODEL MARGIN") && r.contains("FLOOR LOAN"))
        );
        assert!(wide.iter().any(|r| r.matches("DAY").count() == 2));
        let costs = wide
            .iter()
            .find(|r| r.matches("Financing cost").count() == 2)
            .unwrap();
        let (margin, floor) = costs.split_once('│').unwrap();
        assert!(margin.contains("$6.90") && floor.contains("$46.62"));
        let crossing = wide.iter().find(|r| r.starts_with("SALE LINE")).unwrap();
        assert!(crossing.contains(" X "));
        // The margin sale must leave the Floor borrower's candles intact.
        assert!(wide.iter().any(|row| row.contains("░░░")));
        assert!(
            wide.iter()
                .all(|row| !row.chars().skip(width / 2).any(|c| c == '░'))
        );
        let text = wide.join("\n");
        for value in ["$157.67", "$174", "$190", "$34.54", "Lost rebound $1616.37"] {
            assert!(
                text.contains(value) && stacked_text.contains(value),
                "{value}"
            );
        }
        assert_eq!(text.matches("$1616.37").count(), 1);
        assert!(wide.iter().any(|r| r.matches('▼').count() == 2));
    }
    assert_eq!(text_rows(&app, 111, 32), stacked);
}

#[test]
fn wide_results_align_both_bells_and_leave_the_tutorial_alone() {
    let mut app = fresh();
    app.start(Level::Practice, false);
    solve(&mut app);
    assert!(!text_rows(&app, 112, 32).join("\n").contains("MODEL MARGIN"));
    app.start(Level::Bell, false);
    solve(&mut app);
    app.reveal = Some(7);
    let pending = text_rows(&app, 112, 32).join("\n");
    assert!(!pending.contains("<*>") && pending.contains("FLOOR LOAN"));
    app.reveal = None;
    let rows = text_rows(&app, 112, 24);
    assert!(rows.iter().any(|r| r.matches("BELL").count() == 2));
    assert!(rows.iter().any(|r| r.matches("<*>").count() == 2));
    assert!(!rows.join("\n").contains("Lost rebound"));
    assert!(rows.iter().any(|r| r.contains("Held to expiry")));
}

#[test]
fn plain_ascii_is_available_without_sacrificing_cell_alignment() {
    let mut app = fresh();
    app.theme = None;
    let mut bytes = Vec::new();
    draw(
        &mut bytes,
        &app,
        &Sound::Off,
        Output {
            ascii: true,
            indexed: false,
            ..Output::default()
        },
        64,
        24,
    )
    .unwrap();
    assert!(bytes.is_ascii());
    assert!(!String::from_utf8(bytes).unwrap().contains("\x1b[38;"));
    app.input(Char('t'));
    assert_eq!(app.theme, Some(crate::theme::Theme::Amber));
}

fn text_rows(app: &App, width: usize, height: usize) -> Vec<String> {
    screen(app, width, height, Demo::default())
        .rows
        .into_iter()
        .map(|r| r.into_iter().map(|(_, text)| text).collect())
        .collect()
}

#[test]
fn wide_swap_preview_keeps_the_week_still_and_tracks_the_same_card() {
    let mut app = fresh();
    app.wide_terminal = true;
    app.start(Level::Bounce, false);
    let opening = text_rows(&app, 112, 32);
    let first = opening.join("\n");
    for label in [
        "THIS WEEK",
        "DAY 4",
        "CLOSEST LOW",
        "$190 OPEN",
        "CLOSE $196",
        "LOW $168",
        "$157.67",
        "$10.33 above the line",
        "$190 − $22 = $168",
    ] {
        assert!(first.contains(label), "{label}");
    }
    assert!(!first.contains("Premium"));
    for key in [Char(' '), Left, Left, Left] {
        app.input(key);
    }
    let narrow = text_rows(&app, 111, 32);
    assert!(
        narrow
            .join("\n")
            .contains("Day 4 picked. Pick another to swap.")
    );
    let pending = text_rows(&app, 112, 32);
    let preview = pending.join("\n");
    for item in [
        "DAY 4 → 1",
        "IF SWAPPED",
        "NOW D4",
        "IF D1",
        "fall by $10",
        "$0.46 above",
        "NEAR MISS",
        "SWAPS  0 / 1",
    ] {
        assert!(preview.contains(item), "{item}");
    }
    for title in ["MOVE", "WICK", "LOW", "CLOSE", "SALE LINE"] {
        let week = |rows: &[String]| {
            rows.iter()
                .find(|row| row.starts_with(title))
                .unwrap()
                .chars()
                .take(69)
                .collect::<String>()
        };
        assert_eq!(week(&opening), week(&pending));
    }
    for key in [Enter, Char('?'), Char('v'), Escape, Char('t')] {
        app.input(key);
    }
    assert_eq!(pending, text_rows(&app, 112, 32));
    assert_eq!(narrow, text_rows(&app, 111, 32));
    check_layout(&app);
    app.input(Char(' '));
    let staged = text_rows(&app, 112, 32).join("\n");
    for item in [
        "WAS D4",
        "NOW D1",
        "NEAR MISS",
        "$0.46 above",
        "[ 4 ↔ 1 ]",
        "READY TO REPLAY",
    ] {
        assert!(staged.contains(item), "{item}");
    }
    app.input(Back);
    assert_eq!(text_rows(&app, 112, 32), opening);
    assert_eq!((app.round.attempts, app.round.hints), (0, 0));
}

#[test]
fn wide_inspector_follows_the_moved_card_even_if_a_different_day_sells() {
    let mut app = fresh();
    app.wide_terminal = true;
    app.start(Level::Bounce, false);
    for key in [Char('1'), Char('6')] {
        app.input(key);
    }
    let staged = text_rows(&app, 112, 24);
    let text = staged.join("\n");
    for value in [
        "DAY 6",
        "SALE ON D4",
        "WAS D1",
        "NOW D6",
        "Margin sells on day 4.",
    ] {
        assert!(text.contains(value), "{value}");
    }
    // At the swap limit another pick is ignored. Browsing back to the
    // original day follows the other half of the same exchange.
    app.input(Char(' '));
    assert_eq!(text_rows(&app, 112, 24), staged);
    for key in [Right, Right] {
        app.input(key);
    }
    let other = text_rows(&app, 112, 24).join("\n");
    assert!(other.contains("WAS D6") && other.contains("NOW D1"));

    app.start(Level::Double, false);
    app.input(Right);
    let rows = text_rows(&app, 112, 24);
    assert!(
        rows.iter()
            .any(|r| r.contains("SALE ON D4") && r.contains("$6.72 below"))
    );
    assert_eq!(
        rows.iter()
            .filter(|r| r.contains("SALE LINE"))
            .map(|r| r.matches('X').count())
            .sum::<usize>(),
        1
    );
}

#[test]
fn second_swap_compares_against_the_staged_week_and_undo_restores_it() {
    let mut app = App::new(date!(2026 - 12 - 03), Progress::default(), true);
    app.wide_terminal = true;
    for key in [Char('d'), Char('3'), Enter, Char('6'), Left, Left] {
        app.input(key);
    }
    for (width, height) in [(112, 24), (113, 27), (112, 32), (153, 50)] {
        let rows = text_rows(&app, width, height);
        assert!(
            rows.iter()
                .any(|r| r.contains("CURRENT WEEK") && r.contains("DAY 6 → 4"))
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("WOULD SELL") && r.contains("$3.67 below"))
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("Low ") && r.contains("$146") && r.contains("$154"))
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("Current sale on day 6.") && r.contains("Closing bell   ?"))
        );
    }
    app.input(Char(' '));
    let staged = text_rows(&app, 112, 32);
    assert!(staged.join("\n").contains("Margin sells on day 4."));
    for key in [Char('4'), Left, Left, Left] {
        app.input(key);
    }
    check_layout(&app);
    let pending = text_rows(&app, 112, 32);
    assert!(
        pending
            .iter()
            .any(|r| r.contains("NOW D4") && r.contains("IF D1"))
    );
    assert!(
        pending
            .iter()
            .any(|r| r.contains("Low ") && r.contains("$154") && r.contains("$151"))
    );
    app.input(Back);
    assert_eq!(text_rows(&app, 112, 32), staged);
    for key in [Char('4'), Char('1')] {
        app.input(key);
    }
    let done = text_rows(&app, 112, 32);
    assert!(
        done.iter()
            .any(|r| r.contains("WAS D4") && r.contains("NOW D1"))
    );
    assert!(
        done.iter()
            .any(|r| r.contains("Low ") && r.contains("$154") && r.contains("$151"))
    );
    assert!(done.join("\n").contains("[ 6 ↔ 4 ]  [ 4 ↔ 1 ]"));
    app.input(Char('u'));
    assert_eq!(text_rows(&app, 112, 32), staged);
    assert_eq!((app.round.attempts, app.round.hints), (0, 0));
}

#[test]
fn the_draw_cannot_change_a_swap_preview_or_a_staged_week() {
    for level in [Level::Futures, Level::Bell] {
        let [mut low, mut high] = [0, 1].map(|seed| {
            let mut app = fresh();
            app.start(level, false);
            app.round = Round::new(level.board(seed));
            app.wide_terminal = true;
            app
        });
        for key in [
            Char('2'),
            Enter,
            Char('6'),
            Right,
            Char(' '),
            Char('1'),
            Left,
            Char(' '),
        ] {
            low.input(key);
            high.input(key);
            for (width, height) in [(112, 24), (112, 32)] {
                let draft = text_rows(&low, width, height);
                assert_eq!(draft, text_rows(&high, width, height));
                assert!(!draft.join("\n").contains("<*>"));
            }
        }
    }
}

#[test]
fn wide_auction_marks_only_possible_fills_and_keeps_the_same_bid_on_resize() {
    let mut app = fresh();
    app.start(Level::Storm, false);
    app.input(Char('2'));
    let narrow = text_rows(&app, 111, 32);
    assert!(narrow.join("\n").contains("Your limit  $40    ◆ Minute 38"));
    for (width, height) in [(112, 24), (112, 32), (113, 27), (156, 53)] {
        let rows = text_rows(&app, width, height);
        assert!(
            rows.iter()
                .any(|r| r.contains("DUTCH AUCTION") && r.contains("YOUR BID"))
        );
        let marker = rows
            .iter()
            .find(|r| r.contains("YOUR BID") && r.contains('◆'))
            .unwrap();
        let at = marker.chars().position(|ch| ch == '◆').unwrap();
        assert!(rows.iter().any(|r| r.chars().nth(at) == Some('┴')));
        assert!(
            rows.iter()
                .any(|r| r.chars().skip(at - 2).take(5).eq("38:20".chars()))
        );
        let text = rows.join("\n");
        for value in [
            "$40 × 100 tokens",
            "$8,500",
            "$16.30",
            "$8,516.30",
            "$3,000",
            "25:00",
            "05:00",
        ] {
            assert!(text.contains(value), "{value}");
        }
        assert!(!text.contains("Principal lost"));
    }
    assert_eq!(text_rows(&app, 111, 32), narrow);
    app.input(Char('1'));
    let below = text_rows(&app, 112, 32).join("\n");
    assert!(below.contains("Below minimum") && !below.contains('◆'));
    assert_eq!(app.round.attempts, 0);
    app.start(Level::Surplus, false);
    app.input(Char('5'));
    let first = text_rows(&app, 112, 24).join("\n");
    assert!(first.contains("00:00") && first.contains("$63 × 100 tokens"));
}

#[test]
fn wide_strikes_keep_the_bell_secret_and_show_both_costs() {
    let mut app = App::new(date!(2026 - 12 - 03), Progress::default(), true);
    app.input(Char('d'));
    app.input(Char('2'));
    let narrow = text_rows(&app, 111, 32);
    assert!(narrow.join("\n").contains("1 / 2   PICK A STRIKE"));
    for (width, height) in [(112, 24), (113, 32), (156, 53)] {
        let rows = text_rows(&app, width, height);
        assert!(
            rows.iter()
                .any(|r| r.contains("PICK A STRIKE") && r.contains("PUT PAYOUT"))
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("◆   $160") && r.contains("$100") && r.contains("-$53.38"))
        );
        assert!(
            rows.iter()
                .any(|r| r.contains("◆   $174") && r.contains("$0") && r.contains("$46.62"))
        );
        let text = rows.join("\n");
        assert_eq!(text.matches('◆').count(), 4);
        assert!(text.contains("$6,265.46") && text.contains("$7,695"));
    }
    assert_eq!(text_rows(&app, 111, 32), narrow);
    for level in [Level::Futures, Level::Bell] {
        for key in ['1', '2', '3'] {
            let mut choice = |seed| {
                app.round = Round::new(level.board(seed));
                app.input(Char(key));
                text_rows(&app, 112, 32)
            };
            assert_eq!(choice(0), choice(1));
        }
    }
}

#[test]
fn wide_forecast_tracks_strike_and_never_uses_the_hidden_path() {
    let mut app = fresh();
    for (level, range) in [(Level::Squeeze, "$158–$174"), (Level::House, "$165–$175")] {
        app.start(level, false);
        for key in ['1', '2', '3'] {
            app.input(Char(key));
            check_layout(&app);
            let text = text_rows(&app, 112, 32).join("\n");
            assert!(text.contains(range) && !text.contains('◆'));
            if level == Level::Squeeze && key == '2' {
                assert!(text.contains("$0 to $200") && text.contains("-$153.41 to $46.59"));
                assert!(text.contains("$159.28") && !text.contains("$160"));
            }
            if let Puzzle::Path(tape) = &mut app.round.board.puzzle {
                tape.cards[0].change += 1;
            }
            assert_eq!(text_rows(&app, 112, 32).join("\n"), text);
        }
    }
}

#[test]
fn the_line_separates_a_close_call_from_a_sale_before_replay() {
    // At 64x24 ordinary rounding would put $158 and $157.54 in the same row.
    for (width, height) in [
        (62, 24),
        (76, 24),
        (76, 32),
        (111, 32),
        (112, 24),
        (118, 44),
    ] {
        let mut app = fresh();
        for (level, keys, day, (open, low_price, close), gap, sells) in [
            (Level::Practice, "", 1, (172, 157, 178), "$0.59 below", true),
            (Level::Bounce, "", 3, (190, 168, 196), "$10.33 above", false),
            (
                Level::Bounce,
                "14",
                0,
                (180, 158, 186),
                "$0.46 above",
                false,
            ),
            (
                Level::Bounce,
                "15",
                3,
                (168, 146, 174),
                "$11.67 below",
                true,
            ),
        ] {
            app.start(level, false);
            for k in keys.chars() {
                app.input(Char(k));
            }
            let rows = text_rows(&app, width, height);
            // In wide panes the connector and the enlarged day have their
            // own arrows. Locate the wick within the week plot only.
            let chart_width = if width >= WIDE {
                69 + (width - WIDE) / 2
            } else {
                width
            };
            let chart: Vec<String> = rows
                .iter()
                .skip_while(|r| !r.starts_with("WICK"))
                .skip(1)
                .take_while(|r| !r.starts_with("LOW"))
                .map(|r| r.chars().take(chart_width).collect())
                .collect();
            let line = chart
                .iter()
                .position(|row| row.starts_with("SALE LINE├"))
                .expect("visible sale line");
            let low = chart
                .iter()
                .position(|row| row.contains('▼'))
                .expect("plotted wick");
            assert!(chart[line].contains("┄┄┄"));
            assert_eq!(chart[line].contains('X'), sells);
            assert_ne!(low, line);
            assert_eq!(low > line, sells);
            let candles = if level == Level::Practice { 3 } else { 7 };
            let offset = chart[low].chars().position(|c| c == '▼').unwrap() - plot::GUTTER;
            assert_eq!(offset * candles / (chart_width - plot::GUTTER), day);
            if width < WIDE {
                let prices = format!("Open ${open}  →  Low ${low_price}  →  Close ${close}");
                assert!(rows.iter().any(|row| row.contains(&prices)));
            } else {
                let detail: Vec<String> = rows
                    .iter()
                    .map(|r| r.chars().skip(chart_width + 5).collect())
                    .collect();
                let line = detail
                    .iter()
                    .position(|s| s.ends_with("SALE LINE"))
                    .unwrap();
                let low = detail.iter().position(|s| s.contains('▼')).unwrap();
                assert_eq!(detail[line].contains('X'), sells);
                assert_ne!(low, line);
                assert_eq!(low > line, sells);
                for price in [
                    format!("${open} OPEN"),
                    format!("LOW ${low_price}"),
                    format!("CLOSE ${close}"),
                ] {
                    assert!(detail.iter().any(|s| s.contains(&price)), "{price}");
                }
            }
            assert!(rows.iter().any(|row| row.contains(gap)));
            let ascii = output::ascii(&rows.join("\n"));
            assert!(ascii.contains("->") && !ascii.contains(" >  Close"));
            assert!(ascii.contains("SALE LINE+---") || ascii.contains("SALE LINE+-X"));
            assert!(ascii.contains("v Wick low") && ascii.is_ascii());
        }
    }
}

#[test]
fn inspecting_days_is_free_and_the_picked_card_survives_panels() {
    let mut app = fresh();
    app.start(Level::Bounce, false);
    app.input(Right);
    assert!(content(&app).contains("DAY 5    Open $196"));
    assert!(
        matches!(&app.round.phase,Phase::Arrange(plan) if plan.first.is_none() && plan.swaps.is_empty())
    );
    for key in [Char(' '), Left, Char('?'), Char('v')] {
        app.input(key);
    }
    assert!(content(&app).contains("SALE LINE    MARGIN"));
    app.input(Enter);
    assert!(content(&app).contains("Day 5 picked"));
    assert!(content(&app).contains("DAY 4    Open $190"));
    app.input(Char(' '));
    assert!(content(&app).contains("Swaps 1/1"));
    app.input(Char('u'));
    assert!(content(&app).contains("Swaps 0/1"));
    assert_eq!((app.round.attempts, app.round.hints), (0, 0));
    assert!(app.inspect.is_none());
}

#[test]
fn every_desk_option_and_its_receipt_fit_even_in_compact_mode() {
    let mut app = fresh();
    for level in LEVELS {
        let Puzzle::Decision(desk) = level.board(0).puzzle else {
            continue;
        };
        for i in 0..desk.choices().len() {
            app.start(level, false);
            app.input(Char(char::from(b'1' + i as u8)));
            let compact = text_rows(&app, 62, 24).join("\n");
            match desk {
                floor_engine::Desk::Credit => {
                    assert!(compact.contains("Past +24h") && compact.contains("PUTS"))
                }
                floor_engine::Desk::Headroom => {
                    assert!(compact.contains("CASH TODAY") && compact.contains("Repayment cap"))
                }
                _ => assert!(compact.contains("DUTCH AUCTION") && compact.contains("55 min")),
            }
            for _ in 0..2 {
                check_layout(&app);
                app.input(Char('v'));
                check_layout(&app);
                app.input(Enter);
                app.input(Enter);
            }
        }
    }
}

#[test]
fn both_endings_share_the_same_chart_until_the_bell() {
    let mut low = fresh();
    let mut high = fresh();
    for level in [Level::Futures, Level::Bell] {
        for (app, seed) in [(&mut low, 0), (&mut high, 1)] {
            app.start(level, false);
            app.round = Round::new(level.board(seed));
            for key in [Char('2'), Enter, Char('1'), Char('3'), Enter] {
                app.input(key);
            }
        }
        for tick in 1..=8 {
            low.reveal = Some(tick);
            high.reveal = Some(tick);
            check_layout(&low);
            check_layout(&high);
            assert_eq!(content(&low) == content(&high), tick < 8);
            for app in [&low, &high] {
                let frame = text_rows(app, 62, 24).join("\n");
                assert_eq!(frame.contains("<*>"), tick == 8);
                assert!(frame.contains("SALE LINE"));
            }
        }
    }
}

#[test]
fn guide_keeps_the_worked_example_separate_from_hints_and_scrolls_back() {
    let mut app = fresh();
    app.start(Level::Practice, false);
    app.input(Char('?'));
    let example = content(&app);
    assert!(example.contains("$158 LINE") && example.contains("X┄") && example.contains("◆ CLOSE"));
    assert_eq!(app.round.hints, 0);
    let frame =
        |app: &App| draw(&mut Vec::new(), app, &Sound::Off, Output::default(), 64, 24).unwrap();
    app.scroll = 999;
    app.scroll = frame(&app);
    let bottom = app.scroll;
    assert!(bottom > 0 && bottom < 999);
    app.input(crate::app::Key::Up);
    assert_eq!(frame(&app), bottom - 1);
}

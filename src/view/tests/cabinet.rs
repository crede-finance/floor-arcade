use super::*;
use crate::app::Key::Down;

fn wide(app: &App) -> String {
    text_rows(app, WIDE, 32).join("\n")
}

#[test]
fn the_wide_menu_teaches_the_sale_without_playing_a_round() {
    let mut app = fresh();
    let preview = wide(&app);
    for label in [
        "FIRST STEPS",
        "DAY 2",
        "$172 OPEN",
        "LOW $157",
        "SOLD AT $157.59",
        "CLOSE $178",
        "HOLDS 50 TOKENS",
        "0 / 12 solved",
    ] {
        assert!(preview.contains(label), "{label}");
    }
    assert!(
        !text_rows(&app, WIDE - 1, 32)
            .join("\n")
            .contains("FIRST STEPS")
    );
    app.input(Down);
    assert!(wide(&app).contains("STARTING WEEK"));
    app.input(Down);
    assert!(wide(&app).contains("Whose side"));
    app.input(Down);
    assert!(wide(&app).contains("POSSIBLE BELLS"));
    assert_eq!(app.progress, Progress::default());
    assert_eq!(app.round.attempts, 0);
    app.input(Enter);
    assert!(app.daily);
}

#[test]
fn wide_board_selection_preserves_the_map_and_skips_dimmed_rows() {
    let mut app = fresh();
    app.input(Char('b'));
    app.input(Tab);
    assert!(app.page == Page::Boards(1));
    let rows = screen(&app, WIDE, 32, Demo::default()).rows;
    assert!(
        rows.iter()
            .flatten()
            .any(|(ink, text)| *ink == Ghost && text.contains("Steal the Bounce"))
    );
    assert!(
        !text_rows(&app, WIDE - 1, 32)
            .join("\n")
            .contains("Steal the Bounce")
    );
    app.input(Down);
    assert!(app.page == Page::Boards(4));
    assert!(wide(&app).contains("DOUBLE DIP"));
    app.input(Enter);
    assert_eq!(app.round.board.level, Level::Double);
}

#[test]
fn the_demo_marks_the_sale_before_recovering_and_stops_once_closed() {
    use std::time::Duration;
    let app = fresh();
    let mut time = Duration::ZERO;
    for frame in [
        Demo::Open,
        Demo::Dip,
        Demo::Sold,
        Demo::Low,
        Demo::Rising,
        Demo::Crossing,
        Demo::Rebound,
        Demo::Close,
    ] {
        let (step, next) = Demo::at(time);
        assert_eq!(step, frame);
        let s = screen(&app, WIDE, 24, step);
        let has = |needle: &str| s.rows.iter().flatten().any(|(_, t)| t.contains(needle));
        assert_eq!(has("SOLD AT"), step >= Demo::Sold);
        assert_eq!(has("LOW $157"), step >= Demo::Low);
        assert_eq!(has("CLOSE $178"), step == Demo::Close);
        assert_eq!(next.is_none(), step == Demo::Close);
        if let Some(deadline) = next {
            assert!(deadline > time);
            time = deadline;
        }
    }
    assert_eq!(Demo::at(Duration::from_secs(60)), (Demo::default(), None));
}

#[test]
fn every_brief_fits_short_terminals_and_names_the_board_enter_opens() {
    let mut app = fresh();
    let fits = |app: &App| {
        check_layout(app);
        for height in 24..=32 {
            let rows = text_rows(app, WIDE, height);
            assert!(rows.len() <= height - 5);
            assert!(rows.iter().all(|row| row.chars().count() <= WIDE));
        }
    };
    for _ in 0..4 {
        fits(&app);
        app.input(Down);
    }
    for (i, level) in LEVELS.into_iter().enumerate() {
        app.page = Page::Boards(i);
        fits(&app);
        let text = wide(&app);
        assert!(text.contains(&level.title().to_uppercase()));
        assert!(text.contains("YOUR MOVE") && text.contains("GOAL"));
        app.page = Page::Home;
        if i == 0 {
            app.progress.campaign[11] = 1;
        } else {
            app.progress.campaign[11] = 0;
            app.progress.campaign[i - 1] = 1;
        }
        fits(&app);
        assert!(wide(&app).contains(&format!("{:02}  {}", i + 1, level.title())));
        app.input(Enter);
        assert_eq!(app.round.board.level, level);
    }
    app.progress.campaign.fill(1);
    app.input(Char('m'));
    let text = wide(&app);
    assert!(text.contains("PLAY AGAIN") && text.contains("12 / 12 solved"));
    app.input(Enter);
    assert_eq!(app.round.board.level, Level::Bounce);
}

#[test]
fn board_previews_disclose_only_the_decision_at_hand() {
    let mut app = fresh();
    for (i, labels) in [
        (2, &["PUT PREMIUM", "$158 – $174", "$119.46"][..]),
        (3, &["PUT PREMIUM", "$165 – $175"]),
        (
            5,
            &[
                "DUTCH AUCTION",
                "55:00",
                "Paid put $3,000",
                "Principal $8,500",
            ],
        ),
        (6, &["REPAY", "DEFAULT", "Bid to rebuy"]),
        (7, &["Paid put $3,000", "Due $8,400"]),
        (8, &["40 / 100", "6 HOURS"]),
        (9, &["95% REPAYMENT CAP", "5% BUFFER"]),
        (10, &["FINAL PRICE   ?", "$158", "$174"]),
        (11, &["FINAL PRICE   ?", "$159", "$170"]),
    ] {
        app.page = Page::Boards(i);
        let preview = wide(&app);
        for label in labels {
            assert!(preview.contains(label), "board {} missing {label}", i + 1);
        }
        assert!(!preview.contains("STARTING WEEK") && !preview.contains("$4,800"));
    }
    for level in [Level::Futures, Level::Bell] {
        let brief = |seed| {
            let mut s = Sheet {
                width: 55,
                height: 22,
                ..Sheet::default()
            };
            s.board_brief(&level.board(seed));
            s.rows
        };
        assert_eq!(brief(0), brief(1));
    }
}

#[test]
fn daily_preview_matches_the_playable_date_and_keeps_stars_separate() {
    for day in [date!(2026 - 12 - 03), date!(2026 - 12 - 04)] {
        let mut app = App::new(day, Progress::default(), true);
        app.progress.daily.insert(day.to_string(), 2);
        app.input(crate::app::Key::Up);
        let preview = wide(&app);
        assert!(
            preview
                .lines()
                .any(|line| line.contains(&day.to_string()) && line.contains("* * ·"))
        );
        assert!(preview.contains("0 / 12 solved"));
        app.input(Enter);
        let Puzzle::Path(tape) = &app.round.board.puzzle else {
            panic!()
        };
        let Some(floor_engine::Outlook::Bell { low, high }) = tape.outlook() else {
            panic!()
        };
        assert!(preview.contains(&app.round.board.level.title().to_uppercase()));
        assert!(
            preview.contains(&format!("HIGH   ${high}"))
                && preview.contains(&format!("LOW   ${low}"))
        );
    }
}

use super::{app, view};
use app::{App, Effect, Profile};
use app::{Overlay, Page, Turn};
use floor_arcade::{display::Row, terminal::Key::*};
use floor_arcade::{
    display::{self, Display},
    sound::{Cue, Music, Sound},
    storage,
    terminal::Key,
    theme::Theme,
};
use floor_engine::last_bid::SHIFTS;
use floor_engine::{
    Money,
    last_bid::{Bid, Exit, practice::Route},
};
use std::io;

const FIRST: &[Key] = &[Down, Char('2'), Enter, Enter, Char('2'), Enter];
const SECOND: &[Key] = &[Char('2'), Down, Char('3'), Enter, Char('3'), Enter, Enter];
const THIRD: &[Key] = &[
    Char('2'),
    Down,
    Char('3'),
    Enter,
    Char('2'),
    Enter,
    Char('2'),
    Enter,
];

fn press(app: &mut App, keys: &[Key]) {
    for &key in keys {
        app.input(key);
    }
}

fn line(row: &Row) -> String {
    row.iter().map(|(_, text)| text.as_str()).collect()
}

fn body(app: &App) -> String {
    view::screen(app, &Sound::Off, 62, 24)
        .rows
        .iter()
        .map(line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn check_disabled(app: &App, label: &str, reason: &str) {
    let disabled = format!("× {label}");
    for width in [62, 111, 112] {
        let frame = view::screen(app, &Sound::Off, width, 24);
        assert!(
            frame.rows.iter().map(line).any(|row| row
                .split('│')
                .any(|panel| panel.contains(&disabled) && panel.contains(reason))),
            "Missing reason for {label} at {width} columns\n{}",
            body(app),
        );
    }
}

#[test]
fn all_shift_shortcuts_reach_the_expected_receipt_in_solo_and_both_duel_turns() {
    use floor_engine::last_bid::{LateRecovery, Receipt, Shift};

    fn play(app: &mut App, keys: [Key; 4], expected: Receipt) {
        let [a, b, exit, buy] = keys;
        press(app, &[a, Down, b, Enter]);
        if app.overlay == Some(Overlay::PassBoth) {
            assert_eq!([a, b], [Char('1'); 2]);
            app.input(Char('y'));
        }
        press(app, &[exit, Enter, buy]);
        let bought = expected.recovery != LateRecovery::Listed;
        assert_eq!(app.page, Page::Late(expected.position, bought));
        assert!(app.first().is_none() && app.card().is_empty());
        app.input(Enter);
    }

    fn compare(shift: Shift, code: u16, keys: [Key; 4], expected: Receipt) {
        let mut app = App::new(Profile::default());
        app.code = code;
        app.start(shift, false);
        let solo = if shift == SHIFTS[0] && code == 0 && expected.position.exit() == Exit::Hedged {
            let position = expected.position.fills().route(Exit::Local).unwrap();
            position
                .finish(keys[3] == Char('2'))
                .or_else(|_| position.finish(false))
                .unwrap()
        } else {
            expected
        };
        play(&mut app, keys, solo);
        assert_eq!(app.inspected(), Some(solo));
        let profile = app.profile.clone();
        app.start(shift, true);
        play(&mut app, keys, expected);
        assert_eq!(app.page, Page::Handoff);
        assert!(app.first().is_none() && app.card().is_empty());
        app.input(Enter);
        play(&mut app, keys, expected);
        assert_eq!(app.first(), Some(expected));
        assert_eq!(app.inspected(), Some(expected));
        assert_eq!(app.profile, profile);
    }

    fn market(shift: Shift, code: u16) {
        let numbers = [Char('1'), Char('2'), Char('3')];
        let bids = Bid::ALL.into_iter().zip(numbers);
        for (a, first) in bids.clone() {
            for (b, second) in bids.clone() {
                // A disabled shortcut leaves the initial Pass or Local in place.
                let fills = shift
                    .lock_market(code, [a, b])
                    .or_else(|_| shift.lock_market(code, [a, Bid::Pass]))
                    .unwrap();
                for (exit, route) in Exit::ALL.into_iter().zip(numbers) {
                    let position = fills
                        .route(exit)
                        .or_else(|| fills.route(Exit::Local))
                        .unwrap();
                    for (buy, key) in [false, true].into_iter().zip(numbers) {
                        let expected = position
                            .finish(buy)
                            .or_else(|_| position.finish(false))
                            .unwrap();
                        compare(shift, code, [first, second, route, key], expected);
                    }
                }
            }
        }
    }

    for shift in SHIFTS {
        for code in 0..=9999 {
            market(shift, code);
        }
    }
}

#[test]
fn keyboard_clears_all_shifts_and_keeps_each_best_on_replay() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("desk/profile.json");
    let mut app = App::new(storage::load(&path)?);
    app.start(SHIFTS[0], false);
    for (keys, score) in [(FIRST, 38), (SECOND, 37), (THIRD, 53)] {
        press(&mut app, keys);
        let receipt = app.inspected().unwrap();
        assert!(receipt.cleared());
        assert_eq!(receipt.score(), Money::dollars(score));
        assert!(matches!(app.input(Char('c')), Effect::Print));
        assert!(app.card().contains(&format!("Score ${score}")));
        press(&mut app, &[Escape, Enter]);
    }
    assert_eq!(app.page, Page::Home);
    app.start(SHIFTS[0], false);
    app.input(Enter);
    let no_inventory = app.page;
    for key in [Char('2'), Char('3'), Up, Down, Tab, Char(' ')] {
        assert!(matches!(app.input(key), Effect::None));
        assert_eq!(app.page, no_inventory);
    }
    assert_eq!(body(&app).matches('×').count(), 2);
    press(&mut app, &[Enter, Enter]);
    assert!(!app.inspected().unwrap().cleared());
    assert!(app.card().contains("No inventory"));
    assert_eq!(
        app.profile.best_micros,
        [38, 37, 53].map(|s| Some(Money::dollars(s).micros()))
    );
    press(
        &mut app,
        &[Char('m'), Char('s'), Char('j'), Char('j'), Char('t')],
    );
    storage::save(&path, &app.profile)?;
    let saved: Profile = storage::load(&path)?;
    assert_eq!(saved, app.profile);
    assert!(saved.muted && saved.music == Music::Off);
    assert_eq!(saved.theme, Theme::Bbs);
    std::fs::write(
        &path,
        r#"{"campaign":[2,1,3,0,0,0,0,0,0,0,0,0],"muted":true}"#,
    )?;
    assert!(storage::load::<Profile>(&path).is_err());
    Ok(())
}

#[test]
fn duel_conceals_the_first_receipt_and_never_awards_a_solo_record() {
    let mut app = App::new(Profile::default());
    app.start(SHIFTS[1], true);
    assert_eq!(app.shift, SHIFTS[1]);
    let initial = body(&app);
    assert_eq!(app.displayed_role(), floor_engine::Role::Dealer);
    press(&mut app, SECOND);
    assert_eq!(app.page, Page::Handoff);
    for key in [
        Char('r'),
        Char('c'),
        Char('v'),
        Tab,
        Char('h'),
        Enter,
        Char('r'),
        Char('c'),
    ] {
        assert!(matches!(app.input(key), Effect::None | Effect::Play(_)));
        assert!(app.first().is_none());
        assert!(app.card().is_empty());
        assert!(!body(&app).contains("$37"));
    }
    assert_eq!(initial, body(&app));
    press(&mut app, &[Enter, Char('y'), Enter, Enter]);
    assert!(body(&app).contains("PLAYER 1 WINS"));
    assert_eq!(app.inspected().unwrap().score(), Money::ZERO);
    press(&mut app, &[Tab, Char('v')]);
    assert_eq!(app.inspected().unwrap(), app.first().unwrap());
    assert!(body(&app).contains("Price lock"));
    assert_eq!(app.displayed_role(), floor_engine::Role::Dealer);
    app.input(Char('l'));
    let vault = view::screen(&app, &Sound::Off, 62, 24);
    assert!(line(&vault.header).contains("You are the LENDER"));
    assert!(body(&app).contains("Now switch sides. You are the lender."));
    assert!(vault.controls.contains("return to dealer"));
    press(&mut app, &[Tab, Escape]);
    assert!(line(&view::screen(&app, &Sound::Off, 62, 24).header).contains("You are the DEALER"));
    assert_eq!(app.overlay, Some(Overlay::Bill));
    app.input(Escape);
    assert!(app.card().contains("P1 A 95%"));
    assert!(app.card().contains("P2 A Pass"));
    assert!(app.card().contains("floor-arcade last-bid-2 --duel"));
    app.input(Char('r'));
    press(&mut app, SECOND);
    app.input(Enter);
    press(&mut app, SECOND);
    assert!(body(&app).contains("TIE GAME"));
    assert_eq!(app.profile, Profile::default());
}

fn check_layout(app: &App) {
    for (w, h) in [
        (62, 24),
        (62, 30),
        (75, 29),
        (111, 24),
        (112, 24),
        (113, 32),
        (174, 40),
    ] {
        let sheet = view::screen(app, &Sound::Missing, w, h);
        crate::assert_game_copy(app.displayed_role(), &sheet.rows);
        if !app.page.practice() {
            let venue = match app.page {
                Page::Setup(_) | Page::Dealer(..) => "HYPERCORE",
                _ => "ELYSIUM",
            };
            let header = line(&sheet.header);
            assert!(header.contains(venue) && header.contains("SIM"), "{header}");
            assert!(header.contains("LAST BID "), "{header}");
        }
        if app.overlay != Some(Overlay::Help) {
            assert!(
                sheet.rows.len() <= h - 5,
                "{w}x{h} overflow: {} rows\n{}",
                sheet.rows.len(),
                body(app)
            );
        }
        let lines = sheet
            .rows
            .iter()
            .chain([&sheet.header, &sheet.footer])
            .map(line)
            .chain([sheet.controls]);
        for text in lines {
            if app.overlay != Some(Overlay::Help) {
                crate::assert_plain_words(&text);
            }
            let ascii = display::ascii(&text);
            assert!(ascii.is_ascii(), "{text}");
            assert_eq!(ascii.len(), text.chars().count(), "{text}");
            assert!(ascii.len() <= w, "{w}x{h} clipped {text:?}");
        }
    }
}

#[test]
fn decisions_and_receipts_fit_stacked_and_wide_including_short_terminals() {
    let mut app = App::new(Profile::default());
    for route in [Route::ViaHype, Route::Split] {
        app.page = Page::Route(route);
        check_layout(&app);
        for buy in [false, true] {
            app.page = Page::Extra(route, buy);
            check_layout(&app);
            app.page = Page::Ticket(route, buy);
            check_layout(&app);
        }
    }
    for shift in SHIFTS {
        app.start(shift, false);
        for a in Bid::ALL {
            for b in Bid::ALL {
                app.page = Page::Bids {
                    active: 1,
                    bids: [a, b],
                };
                check_layout(&app);
                let Ok(fills) = shift.lock([a, b]) else {
                    continue;
                };
                for exit in Exit::ALL {
                    let Some(position) = fills.route(exit) else {
                        continue;
                    };
                    app.page = Page::Inventory(fills, exit);
                    check_layout(&app);
                    for buy in [false, true] {
                        app.page = Page::Late(position, buy);
                        check_layout(&app);
                        let Ok(r) = position.finish(buy) else {
                            continue;
                        };
                        app.page = Page::Result(r);
                        app.turn = Turn::Second(Box::new(r));
                        check_layout(&app);
                        for key in ['v', 'c'] {
                            app.input(Char(key));
                            check_layout(&app);
                            if key == 'v' {
                                assert_eq!(app.overlay, Some(Overlay::Bill));
                                app.input(Char('l'));
                                assert_eq!(app.overlay, Some(Overlay::Vault));
                                check_layout(&app);
                                app.input(Escape);
                            }
                            app.input(Escape);
                        }
                        app.turn = Turn::Solo;
                    }
                }
            }
        }
    }
}

#[test]
fn shared_renderer_handles_resize_ascii_scrolling_and_quit() -> io::Result<()> {
    let mut app = App::new(Profile::default());
    let mut output = Display {
        ascii: true,
        ..Display::default()
    };
    let mut buf = vec![];
    display::draw(&mut buf, output, 63, 24, |_, _| unreachable!())?;
    assert!(String::from_utf8_lossy(&buf).contains("Resize"));
    // The full scored-shift guide is longer than the starter practice guide.
    app.start(SHIFTS[0], false);
    app.input(Char('?'));
    check_layout(&app);
    let guide = body(&app);
    assert!(guide.find("1. Bid on two lots.").unwrap() < guide.find("SOURCES").unwrap());
    output.scroll = usize::MAX;
    buf.clear();
    let offset = display::draw(&mut buf, output, 64, 24, |w, h| {
        view::screen(&app, &Sound::Off, w, h)
    })?;
    assert!(offset > 0);
    assert!(buf.is_ascii());
    assert!(String::from_utf8_lossy(&buf).contains("Q quits."));
    assert!(String::from_utf8_lossy(&buf).contains("simulated transfers."));
    app.input(Char('q'));
    check_layout(&app);
    app.input(Escape);
    assert!(!app.quitting());
    app.input(Char('q'));
    assert!(matches!(app.input(Char('y')), Effect::Exit));
    Ok(())
}

#[test]
fn stage_music_and_cues_follow_public_decisions() {
    use floor_arcade::{feedback::Scene, sound::Track};
    let mut app = App::new(Profile::default());
    assert_eq!(app.track(), Some(Track::Menu));
    app.practice();
    assert_eq!(app.track(), Some(Track::LastBid));
    let before = app.page;
    app.input(Char('j'));
    assert_eq!(app.page, before);
    assert_eq!(app.track(), None);
    assert_eq!(app.profile.music, Music::Menu);
    app.input(Char('m'));
    assert_eq!(app.track(), Some(Track::Menu));
    app.input(Char('j'));
    assert_eq!(app.track(), None);
    press(&mut app, &[Char('s'), Char('j')]);
    assert_eq!(app.track(), None);
    app.input(Char('s'));
    app.start(SHIFTS[1], true);
    assert!(app.overlay.is_none());
    press(&mut app, &SECOND[..3]);
    assert!(matches!(app.input(Enter), Effect::Play(Cue::Commit)));
    press(&mut app, &[Char('3'), Enter]);
    assert!(matches!(app.input(Enter), Effect::Play(Cue::Lock)));
    assert!(matches!(app.scene(), Scene::Quiet));
    assert_eq!(app.track(), None);
    assert_eq!(app.page, Page::Handoff);
    app.input(Enter);
    assert_eq!(app.track(), Some(Track::LastBid));
    press(&mut app, &SECOND[..SECOND.len() - 1]);
    assert!(matches!(app.input(Enter), Effect::Delivery(Cue::Lock)));
    assert!(matches!(app.scene(), Scene::Quiet));
    assert_eq!(app.profile, Profile::default());
}

#[test]
fn last_clear_plays_once_in_any_order_and_replay_keeps_the_record() {
    use floor_arcade::feedback::Animation;
    use std::time::{Duration, Instant};
    let mut app = App::new(Profile::default());
    app.start(SHIFTS[2], false);
    press(&mut app, THIRD);
    assert!(app.award.record && !app.award.complete);
    app.start(SHIFTS[0], false);
    press(&mut app, FIRST);
    assert_eq!(app.profile.cleared(0), 2);
    app.start(SHIFTS[1], false);
    press(&mut app, &SECOND[..SECOND.len() - 1]);
    assert!(matches!(
        app.input(Enter),
        Effect::Delivery(Cue::Stars {
            count: 1,
            complete: true
        })
    ));
    assert_eq!(app.profile.cleared(0), 3);
    let mut clock = Animation::default();
    let now = Instant::now();
    for ms in [0, 380, 700, 2500] {
        app.lights = clock.frame(app.scene(), now + Duration::from_millis(ms), false);
        check_layout(&app);
        assert_eq!(body(&app).contains("NEW RECORD"), ms == 380 || ms == 700);
        assert_eq!(body(&app).contains("ALL CLEAR"), ms == 2500);
    }
    app.input(Char('r'));
    press(&mut app, SECOND);
    assert!(!app.award.record && !app.award.complete);
    assert_eq!(app.profile.cleared(0), 3);
}

#[test]
fn old_music_preference_survives_a_profile_upgrade() {
    let old =
        r#"{"best_micros":[5300000,null,null],"theme":"amber","muted":false,"music_off":true}"#;
    let mut app = App::new(serde_json::from_str(old).unwrap());
    assert_eq!(app.music, Music::Off);
    assert_eq!(app.track(), None);
    press(&mut app, &[Char('j'), Char('j')]);
    let saved: Profile =
        serde_json::from_str(&serde_json::to_string(&app.profile).unwrap()).unwrap();
    assert_eq!(saved.best_micros[0], Some(5_300_000));
    assert_eq!(saved.music, Music::Menu);
}

#[test]
fn duel_requires_explicit_pass_and_abandonment() {
    let mut app = App::new(Profile::default());
    app.code = 1;
    app.start(SHIFTS[0], true);
    app.input(Enter);
    assert_eq!(app.overlay, Some(Overlay::PassBoth));
    check_layout(&app);
    app.input(Enter);
    assert!(matches!(app.page, Page::Bids { .. }));
    press(&mut app, &[Enter, Char('y'), Enter, Enter]);
    assert_eq!(app.page, Page::Handoff);
    press(&mut app, &[Char('?'), Escape, Escape]);
    assert_eq!(app.overlay, Some(Overlay::Abandon));
    check_layout(&app);
    press(&mut app, &[Escape, Enter, Char('m')]);
    assert!(matches!(app.turn, Turn::Second(_)));
    assert_eq!(app.overlay, Some(Overlay::Abandon));
    assert!(app.card().is_empty());
    press(&mut app, &[Escape, Enter, Char('y'), Enter, Enter]);
    assert!(app.card().contains("--duel --code 1"));
    assert_eq!(app.first(), app.inspected());
    check_layout(&app);
    press(&mut app, &[Char('n'), Escape, Char('y')]);
    assert_eq!(app.code, 2);
    assert_eq!(app.page, Page::Home);
    assert_eq!(app.profile, Profile::default());
}

#[test]
fn markets_keep_separate_records_and_award_partial_credit() {
    let mut app = App::new(Profile::default());
    app.start(SHIFTS[0], false);
    press(&mut app, &[Char('3'), Down, Char('2'), Enter, Enter, Enter]);
    app.code = 1;
    app.start(SHIFTS[0], false);
    press(&mut app, &[Enter, Enter, Enter]);
    assert!(app.card().contains("--code 1"));
    let saved: Profile =
        serde_json::from_str(&serde_json::to_string(&app.profile).unwrap()).unwrap();
    assert_eq!(app::best(&saved, 1, SHIFTS[0]), Some(Money::ZERO));
    assert!(app::best(&saved, 0, SHIFTS[0]).is_some());
    assert_eq!(saved.cleared(1), 0);
}

#[test]
fn old_generated_records_do_not_grade_new_markets() {
    let old = serde_json::json!({"best_micros":[38000000,null,null],"theme":"amber","muted":false,"markets":{"7":[99000000,null,null]}});
    let profile: Profile = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(app::best(&profile, 0, SHIFTS[0]), Some(Money::dollars(38)));
    assert_eq!(app::best(&profile, 7, SHIFTS[0]), None);
    assert_eq!(
        serde_json::to_value(profile).unwrap()["markets"],
        old["markets"]
    );
}

#[test]
fn generated_forecasts_and_cash_tradeoff_are_visible_before_locking() {
    let mut app = App::new(Profile::default());
    for code in [1, 4, 6, 7, 8, 9999] {
        app.code = code;
        for shift in SHIFTS {
            app.start(shift, false);
            assert!(
                body(&app)
                    .split_whitespace()
                    .collect::<String>()
                    .contains(&shift.outlook(code).split_whitespace().collect::<String>())
            );
            assert_eq!(app.displayed_role(), floor_engine::Role::Dealer);
            check_layout(&app);
            press(&mut app, &[Escape]);
            assert_eq!(app.page, Page::Home);
        }
    }
    app.code = 7;
    app.start(SHIFTS[0], true);
    assert!(body(&app).contains("Bridge $604 Lock $613 C $564 +$30"));
    press(&mut app, &[Char('3'), Enter, Char('3')]);
    assert!(body(&app).contains("$508.30"));
    check_layout(&app);
    press(
        &mut app,
        &[
            Enter,
            Enter,
            Enter,
            Char('3'),
            Enter,
            Char('2'),
            Enter,
            Char('2'),
            Enter,
        ],
    );
    assert!(body(&app).contains("PLAYER 2 WINS"));
    assert_eq!(app.first().unwrap().score(), Money::cents(3030));
    assert_eq!(app.inspected().unwrap().score(), Money::cents(5130));
    check_layout(&app);
}

#[test]
fn first_bids_and_hypercore_auction_keep_the_financial_figures_to_fifteen() {
    let mut app = App::new(Profile::default());
    let check = |app: &App| {
        for (width, height) in [(62, 24), (124, 40)] {
            crate::assert_price_count(&view::screen(app, &Sound::Off, width, height).rows);
        }
    };
    app.start(SHIFTS[0], false);
    check(&app);
    press(&mut app, &[Char('3'), Down, Char('2')]);
    check(&app);
    app.hypercore();
    check(&app);
    press(&mut app, &[Char('2'), Enter]);
    check(&app);
    press(&mut app, &[Char('3'), Up]);
    check(&app);
}

#[test]
fn hypercore_sale_amounts_share_a_column_in_stacked_and_split_views() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    press(&mut app, &[Char('2'), Enter, Char('3'), Up]);
    for width in [62, 76, 111, 112, 113, 124, 156] {
        let frame = view::screen(&app, &Sound::Off, width, 24);
        let rows: Vec<_> = frame.rows.iter().map(line).collect();
        let column = |amount: &str| {
            let row = rows.iter().find(|row| row.contains(amount)).unwrap();
            let (before, _) = row.split_once(amount).unwrap();
            assert!(before.ends_with("  "), "{width}: {row}");
            before.chars().count()
        };
        let local = column("$708 now");
        assert_eq!(local, column("Price set in 60m"), "{width}");
        assert_eq!(local, column("$715.81 after fee"), "{width}");
        assert_eq!(local, column("$718.81 now"), "{width}");
    }
}

#[test]
fn hypercore_keyboard_and_receipt_stay_separate_from_the_campaign() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    check_layout(&app);
    let opening = view::screen(&app, &Sound::Off, 62, 24);
    assert!(line(&opening.header).contains("You are the DEALER"));
    assert!(!body(&app).contains("You are the DEALER"));
    assert!(body(&app).contains("FOUR AUCTIONS"));
    assert!(body(&app).contains("YOUR STARTING CASH"));
    assert!(opening.controls.contains("F change bridge fee"));
    app.input(Char('?'));
    assert!(body(&app).contains("This rush remixes four cases."));
    check_layout(&app);
    app.input(Escape);
    press(&mut app, &[Char('2'), Enter, Char('3'), Up]);
    check_layout(&app);
    assert!(
        line(&view::screen(&app, &Sound::Off, 62, 24).header).contains("You are the DEALER")
            && body(&app).contains("next auction")
    );
    app.input(Enter);
    assert!(body(&app).contains("refill +60m"));
    press(&mut app, &[Char('3'), Up]);
    check_layout(&app);
    assert!(body(&app).contains("▸ Use a fast bridge"));
    assert!(body(&app).contains("× Sell my five"));
    press(&mut app, &[Down, Enter]);
    assert!(body(&app).contains("Stock 5"));
    app.input(Up);
    assert!(body(&app).contains("▸ Sell my five"));
    check_layout(&app);
    press(&mut app, &[Enter, Char('2')]);
    check_layout(&app);
    let last = body(&app);
    assert!(
        line(&view::screen(&app, &Sound::Off, 62, 24).header).contains("You are the DEALER")
            && !last.contains("next auction")
    );
    app.input(Enter);
    check_layout(&app);
    assert!(body(&app).contains("TARGET MET") && body(&app).contains("-$37.46"));
    assert!(
        body(&app)
            .lines()
            .any(|row| row.contains("for comparison") && row.contains("-$37.46"))
    );
    assert!(body(&app).contains("Bid 95%") && body(&app).contains("sell an hour later"));
    for heading in ["YOUR RESULT", "How you sold", "Price date", "If sold later"] {
        assert!(body(&app).contains(heading));
    }
    assert!(!body(&app).contains("This rush remixes"));
    assert!(app.profile.finished_hyper);
    app.profile.finished_hyper = false;
    assert_eq!(app.profile, Profile::default());
    press(
        &mut app,
        &[
            Char('r'),
            Char('f'),
            Char('f'),
            Enter,
            Char('3'),
            Down,
            Down,
        ],
    );
    let offline = body(&app);
    check_disabled(&app, "Use a fast bridge", "Bridge offline");
    check_disabled(&app, "Sell my five", "No stock leased");
    assert!(offline.contains("▸ Sell these on Elysium"));
    app.input(Up);
    assert!(body(&app).contains("▸ Move these to HyperCore"));
    check_layout(&app);
    app.input(Char('m'));
    assert_eq!(app.page, Page::Home);
}

#[test]
fn hypercore_third_hints_finish_every_setup_from_the_keyboard() {
    use floor_engine::last_bid::hypercore::{LOTS, Route, TARGET};
    fn hints(app: &mut App) {
        assert_eq!(app.hints, 0);
        let before = app.page;
        for n in 1..=3 {
            app.input(Char('h'));
            assert_eq!(app.page, before);
            assert!(body(app).contains(&format!("HINT {n}")));
            check_layout(app);
        }
    }
    for key in ['1', '2'] {
        for changes in 0..3 {
            let mut app = App::new(Profile::default());
            app.hypercore();
            for _ in 0..changes {
                app.input(Char('f'));
            }
            hints(&mut app);
            press(&mut app, &[Char(key), Enter]);
            for _ in LOTS {
                hints(&mut app);
                let Page::Dealer(desk, ..) = app.page else {
                    panic!()
                };
                let (bid, route) = desk.suggested().unwrap();
                let text = body(&app);
                assert!(text.contains(app::bid_name(bid)), "{text}");
                let shortcut = match bid {
                    Bid::Pass => '1',
                    Bid::Low => '2',
                    Bid::High => '3',
                };
                app.input(Char(shortcut));
                if bid != Bid::Pass {
                    for _ in Route::ALL {
                        if app.page == Page::Dealer(desk, bid, route) {
                            break;
                        }
                        app.input(Down);
                    }
                    let frame = view::screen(&app, &Sound::Off, 62, 24);
                    assert!(frame.controls.contains("Enter buy"));
                    let label = match route {
                        Route::Local => "Sell these on Elysium",
                        Route::Native => "Move these to HyperCore",
                        Route::Instant => "Use a fast bridge",
                        Route::Stock => "Sell my five",
                    };
                    assert!(
                        text.split("HINT 3").last().unwrap().contains(label),
                        "{text}"
                    );
                }
                assert_eq!(app.page, Page::Dealer(desk, bid, route));
                check_layout(&app);
                app.input(Enter);
            }
            let Page::Dealer(desk, ..) = app.page else {
                panic!()
            };
            assert!(desk.closing_profit().unwrap() >= TARGET);
            assert!(body(&app).contains("TARGET MET"));
            app.input(Char('h'));
            assert_eq!(app.hints, 0);
            check_layout(&app);
        }
    }
}

#[test]
fn hypercore_explains_missed_lots_and_losses_at_close() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    press(&mut app, &[Enter, Enter, Enter, Enter, Enter]);
    check_layout(&app);
    assert!(body(&app).contains("Lot 4 could earn $22.39"));
    press(
        &mut app,
        &[
            Char('r'),
            Enter,
            Enter,
            Enter,
            Char('2'),
            Down,
            Enter,
            Enter,
        ],
    );
    check_layout(&app);
    assert!(body(&app).contains("Lot 3 lost $37.46"));
}

#[test]
fn hypercore_can_plan_an_exit_around_an_offline_bridge_before_bidding() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    press(&mut app, &[Char('2'), Char('f'), Char('f'), Enter]);
    press(&mut app, &[Tab, Char(' ')]);
    assert!(body(&app).contains("▸ Sell my five"));
    app.input(Up);
    assert!(body(&app).contains("▸ Move these to HyperCore"));
    press(&mut app, &[Tab, Char('3'), Enter]);
    let next = body(&app);
    assert!(next.contains("refill +60m") && next.contains("× Sell my five"));
    check_disabled(&app, "Sell my five", "Refill at +60m");
    check_disabled(&app, "Use a fast bridge", "Bridge offline");
    press(&mut app, &[Tab, Char(' ')]);
    assert!(body(&app).contains("▸ Sell these on Elysium"));
    press(&mut app, &[Enter, Up]);
    assert!(body(&app).contains("▸ Sell my five"));
    assert!(!body(&app).contains("Refill at +60m"));
}

#[test]
fn cash_and_bridge_restrictions_can_apply_to_the_same_exit() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    press(&mut app, &[Char('f'), Char('f'), Enter]);
    for _ in 0..2 {
        press(&mut app, &[Char('3'), Down, Enter]);
    }
    check_disabled(
        &app,
        "Use a fast bridge",
        "Need $831.93 cash, Bridge offline",
    );
    check_disabled(&app, "Sell my five", "Need $831.93 cash, No stock leased");
    check_layout(&app);
    app.input(Enter);
    check_disabled(&app, "Use a fast bridge", "Bridge offline");
    assert!(!body(&app).contains("Need $831.93"));
}

#[test]
fn hypercore_pass_only_takes_one_enter_then_only_funded_bids_are_selectable() {
    let mut app = App::new(Profile::default());
    app.hypercore();
    press(&mut app, &[Enter]);
    for _ in 0..2 {
        press(&mut app, &[Char('3'), Down, Enter]);
    }
    let pass = app.page;
    for key in [Char('2'), Char('3'), Left, Right, Down, Up, Tab, Char(' ')] {
        assert!(matches!(app.input(key), Effect::None));
        assert_eq!(app.page, pass);
    }
    check_layout(&app);
    let text = body(&app);
    for label in [
        "Cash $748.89",
        "sale +90m",
        "$831.93",
        "Need $83.04 more",
        "▸ 1  Pass",
        "× 2  95% of",
        "× 3  97% of",
        "× Sell these on Elysium",
        "× Move these to HyperCore",
        "× Use a fast bridge",
        "× Sell my five",
        "Pass only",
    ] {
        assert!(text.contains(label), "{text}");
    }
    assert_eq!(text.matches('▸').count(), 1);
    for route in [
        "Sell these on Elysium",
        "Move these to HyperCore",
        "Use a fast bridge",
        "Sell my five",
    ] {
        check_disabled(&app, route, "Need $831.93 cash");
    }
    check_disabled(&app, "2  95% of", "Need $83.04 more");
    check_disabled(&app, "3  97% of", "Need $100.55 more");
    let controls = view::screen(&app, &Sound::Off, 62, 24).controls;
    assert_eq!(controls, "Enter pass   R restart");

    assert!(matches!(app.input(Enter), Effect::Play(Cue::Commit)));
    check_layout(&app);
    let last = body(&app);
    assert!(last.contains("LOT 4 / 4") && last.contains("Need $7.31 more"));
    assert!(last.contains("IF YOU PAY $740.61"));
    assert!(last.contains("Pick 2 to buy.") && !last.contains("Pick 2 or 3"));
    assert!(
        view::screen(&app, &Sound::Off, 62, 24)
            .controls
            .starts_with("1-2 price")
    );
    press(&mut app, &[Left, Up]);
    let affordable = app.page;
    assert!(body(&app).contains("▸ 2  95% of") && body(&app).contains("▸ Use a fast bridge"));
    app.input(Char('3'));
    assert_eq!(app.page, affordable);
    app.input(Right);
    assert!(body(&app).contains("▸ 1  Pass"));
    press(&mut app, &[Right, Enter]);
    check_layout(&app);
    let ticket = body(&app);
    assert!(ticket.contains("ALL TRANSFERS SETTLED"));
    assert!(ticket.contains("Cash $1,520.87"));
    assert!(ticket.contains("95%   Fast"));
}

#[test]
fn hypercore_all_key_sequences_skip_disabled_choices_and_reach_close() {
    use floor_engine::last_bid::hypercore::{Desk, LOTS, Route, Terms};

    fn play(app: &mut App, desk: Desk) -> usize {
        let start = app.page;
        assert_eq!(start, Page::Dealer(desk, Bid::Pass, Route::Local));
        if desk.lot().is_none() {
            assert_eq!(desk.history().count(), LOTS.len());
            app.input(Enter);
            assert_eq!(app.page, Page::Home);
            return 1;
        }

        let mut finished = 0;
        let routes: Vec<_> = Route::ALL
            .into_iter()
            .filter(|&route| desk.check(Bid::Low, route).is_ok())
            .collect();
        for (bid, key) in Bid::ALL.into_iter().zip(['1', '2', '3']) {
            let selected = if desk.check(bid, Route::Local).is_ok() {
                bid
            } else {
                Bid::Pass
            };
            for steps in 0..Route::ALL.len() {
                app.page = start;
                app.input(Char(key));
                for _ in 0..steps {
                    app.input(Down);
                }
                let route = if routes.is_empty() {
                    Route::Local
                } else {
                    routes[steps % routes.len()]
                };
                assert_eq!(app.page, Page::Dealer(desk, selected, route));
                let mut next = desk;
                next.submit(selected, route).unwrap();
                assert!(matches!(app.input(Enter), Effect::Play(Cue::Commit)));
                finished += play(app, next);
            }
        }
        finished
    }

    for (stocked, key) in [(false, '1'), (true, '2')] {
        let fees = [Some(Money::dollars(3)), Some(Money::ZERO), None];
        for (cycles, premium) in fees.into_iter().enumerate() {
            let mut app = App::new(Profile::default());
            app.hypercore();
            press(&mut app, &[Char(key)]);
            for _ in 0..cycles {
                app.input(Char('f'));
            }
            app.input(Enter);
            let desk = Desk::new(Terms { stocked, premium });
            let choices = Bid::ALL.len() * Route::ALL.len();
            assert_eq!(play(&mut app, desk), choices.pow(LOTS.len() as u32));
            assert!(app.profile.finished_hyper);
            app.profile.finished_hyper = false;
            assert_eq!(app.profile, Profile::default());
        }
    }
}

#[test]
fn hints_leave_the_board_visible_including_numbered_markets() {
    let mut app = App::new(Profile::default());
    let hints = |app: &mut App| {
        for n in 1..=3 {
            app.input(Char('h'));
            check_layout(app);
            assert!(body(app).contains(&format!("HINT {n}")));
        }
    };
    app.practice();
    hints(&mut app);
    app.input(Enter);
    hints(&mut app);
    for code in [0, 1, 9999] {
        app.code = code;
        for shift in SHIFTS {
            app.start(shift, false);
            press(&mut app, &[Char('2'), Down, Char('3')]);
            hints(&mut app);
            app.input(Enter);
            app.input(Char('3'));
            hints(&mut app);
            app.input(Enter);
            hints(&mut app);
        }
    }
}

#[test]
fn dealer_bill_reconciles_both_sales_before_switching_sides() {
    let mut app = App::new(Profile::default());
    app.start(SHIFTS[0], false);
    assert!(body(&app).contains("Then the price falls or rises. Your score is the lower profit."));
    press(&mut app, &[Char('h'), Char('h'), Char('h')]);
    assert!(body(&app).contains("Pass on A. Bid 95% on B."));
    for (route, buy, parts) in [
        ('2', '2', "$594 + $525 + $579 = $1,698"),
        ('1', '1', "$594 + $536 = $1,130"),
    ] {
        app.start(SHIFTS[0], false);
        press(
            &mut app,
            &[
                Char('3'),
                Down,
                Char('2'),
                Enter,
                Char(route),
                Enter,
                Char(buy),
                Enter,
            ],
        );
        if buy == '1' {
            assert!(body(&app).contains("Lot C would have added $15."));
        }
        check_layout(&app);
        app.input(Char('v'));
        check_layout(&app);
        assert_eq!(app.displayed_role(), floor_engine::Role::Dealer);
        let bill = body(&app);
        for amount in ["A   bought $582", "B   bought $570", "Bid fees", parts] {
            assert!(bill.contains(amount), "{bill}");
        }
        if buy == '2' {
            for amount in [
                "$525 (price fell)",
                "$640 (price rose)",
                "C   bought $564, sold $579",
                "$1,698 - $1,716 - $2 = a loss of $20",
            ] {
                assert!(bill.contains(amount), "{bill}");
            }
        }
        app.input(Char('l'));
        assert!(body(&app).contains("Now switch sides. You are the lender."));
        app.input(Escape);
        assert_eq!(body(&app), bill);
    }
}

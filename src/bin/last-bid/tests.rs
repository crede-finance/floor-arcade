use super::*;
use app::{Overlay, Page, Turn};
use floor_arcade::{display::Row, terminal::Key::*};
use floor_engine::{
    Money,
    last_bid::{Bid, Exit, practice::Route},
};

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

#[test]
fn practice_reprices_the_shared_leg_and_does_not_count_as_a_shift() {
    let mut app = App::new(Profile::default());
    app.input(Char('p'));
    assert!(body(&app).contains("-$13.75"));
    app.input(Right);
    assert!(body(&app).contains("+$14.88"));
    app.input(Enter);
    assert!(body(&app).contains("+$9.80"));
    assert!(!body(&app).contains("-$7.42"));
    press(&mut app, &[Char('2'), Enter]);
    assert!(body(&app).contains("-$7.42"));
    assert!(body(&app).contains("-$22.30"));
    assert_eq!(app.profile, Profile::default());
    app.input(Enter);
    assert!(matches!(app.page, Page::Bids { .. }));
    assert_eq!(app.shift, SHIFTS[0]);
}

#[test]
fn blocked_commitments_keep_the_draft_and_reveal_nothing() {
    let mut app = App::new(Profile::default());
    press(&mut app, &[Char('1'), Left, Tab, Char('3')]);
    let draft = app.page;
    assert!(body(&app).contains("Short by $12.50"));
    assert!(matches!(app.input(Enter), Effect::Play(Cue::Miss)));
    assert_eq!(app.page, draft);
    for key in [
        Char('h'),
        Char('h'),
        Char('h'),
        Enter,
        Char('?'),
        Escape,
        Char('c'),
    ] {
        app.input(key);
        assert_eq!(app.page, draft);
        for hidden in ["Rival 96%", "$120 settlement", "$579"] {
            assert!(!body(&app).contains(hidden));
        }
    }
    assert_eq!(app.hints, 3);
    press(&mut app, &[Char('2'), Enter]);
    assert_eq!(app.hints, 0);
    assert!(body(&app).contains("Rival 96%"));
    assert!(!body(&app).contains("$579"));
    press(&mut app, &[Char('3'), Enter, Char('2'), Enter]);
    assert!(matches!(app.page, Page::Late(_, true)));
    assert!(body(&app).contains("Short by $22"));
    press(&mut app, &[Left, Enter, Char('v')]);
    assert!(body(&app).contains("Still listed"));
    assert_eq!(app.inspected().unwrap().score(), Money::dollars(30));
}

#[test]
fn keyboard_clears_all_shifts_and_keeps_each_best_on_replay() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("desk/profile.json");
    let mut app = App::new(storage::load(&path)?);
    app.input(Char('1'));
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
    press(&mut app, &[Char('1'), Enter, Char('3'), Enter, Enter]);
    assert!(!app.inspected().unwrap().cleared());
    assert!(app.card().contains("No inventory"));
    assert_eq!(
        app.profile.best_micros,
        [38, 37, 53].map(|s| Some(Money::dollars(s).micros()))
    );
    press(&mut app, &[Char('m'), Char('s'), Char('j'), Char('t')]);
    storage::save(&path, &app.profile)?;
    let saved: Profile = storage::load(&path)?;
    assert_eq!(saved, app.profile);
    assert!(saved.muted && saved.music_off);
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
    press(&mut app, &[Down, Down, Char('d')]);
    assert_eq!(app.shift, SHIFTS[1]);
    let initial = body(&app);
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
    press(&mut app, &[Enter, Enter, Enter]);
    assert!(body(&app).contains("PLAYER 1 WINS"));
    assert_eq!(app.inspected().unwrap().score(), Money::ZERO);
    press(&mut app, &[Tab, Char('v')]);
    assert_eq!(app.inspected().unwrap(), app.first().unwrap());
    assert!(body(&app).contains("Buyer short"));
    press(&mut app, &[Tab, Escape]);
    assert!(app.card().contains("P1  A 95%"));
    assert!(app.card().contains("P2  A Pass"));
    assert!(app.card().contains("last-bid --shift 2 --duel"));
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
    for i in 0..=SHIFTS.len() {
        app.menu = i;
        check_layout(&app);
    }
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
    app.input(Char('?'));
    check_layout(&app);
    output.scroll = usize::MAX;
    buf.clear();
    let offset = display::draw(&mut buf, output, 64, 24, |w, h| {
        view::screen(&app, &Sound::Off, w, h)
    })?;
    assert!(offset > 0);
    assert!(buf.is_ascii());
    assert!(String::from_utf8_lossy(&buf).contains("Q quits."));
    app.input(Char('q'));
    check_layout(&app);
    app.input(Escape);
    assert!(!app.quitting());
    app.input(Char('q'));
    assert!(matches!(app.input(Char('y')), Effect::Exit));
    Ok(())
}

#[test]
fn cli_rejects_bad_shifts_and_ambiguous_starts() {
    for flags in [
        "--shift 4",
        "--shift 0",
        "--practice --duel",
        "--practice --shift 1",
        "--mono --theme amber",
    ] {
        assert!(
            Args::try_parse_from(["last-bid"].into_iter().chain(flags.split_whitespace())).is_err()
        );
    }
    let args = Args::try_parse_from(["last-bid", "--duel", "--shift", "3", "--theme", "phosphor"])
        .unwrap();
    assert!(args.duel && args.shift == Some(3) && args.theme == Some(Theme::Phosphor));
}

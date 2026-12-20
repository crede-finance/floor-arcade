//! End-of-session views. The card stays selectable as a single column. Quit
//! is a small modal over the same paused page, including any unfinished swap.
use super::super::{ARCADE, cabinet::stars};
use super::*;
use floor_engine::{LEVELS, Role};

impl Sheet {
    pub(in crate::view) fn wide_complete(&mut self, app: &App) {
        let total = app.progress.total();
        self.caption(
            "CAMPAIGN COMPLETE",
            "All 12 solved",
            format!("{total} / 36 STARS"),
        );
        self.spread(None, |l, r| {
            l.section("YOUR BEST RUNS", "12 / 12 SOLVED");
            l.space();
            l.split(
                (Net, "NO.   PUZZLE               ROLE".into()),
                (Net, "BEST".into()),
            );
            for (i, level) in LEVELS.into_iter().enumerate() {
                let role = match level.role() {
                    Role::Borrower => "Save margin",
                    Role::Trader => "Villain",
                    Role::Lender | Role::Dealer => "Floor",
                };
                l.rows.push(vec![
                    (Net, format!("{:02}    ", i + 1)),
                    (Heading, format!("{:<21}", level.title())),
                    (Net, format!("{role:<w$}", w = l.width - 32)),
                    (Logo, stars(app.progress.campaign[i])),
                ]);
            }
            l.space();
            l.separator();
            l.space();
            l.section(
                "[B] Replay a board",
                format!("{} stars still available", 36 - total),
            );
            r.section("BY ROLE", "BEST STARS");
            r.space();
            for role in [Role::Borrower, Role::Trader, Role::Lender] {
                let (points, possible) = LEVELS
                    .into_iter()
                    .zip(app.progress.campaign)
                    .filter(|(level, _)| level.role() == role)
                    .fold((0, 0), |(points, max), (_, score)| {
                        (points + usize::from(score), max + 3)
                    });
                let score = format!("{points} / {possible}");
                r.rows.push(vec![
                    (Heading, format!("{:<19}", role.name())),
                    (Up, "█".repeat(points)),
                    (Dim, "░".repeat(possible - points)),
                    (Bright, format!("{score:>w$}", w = r.width - 19 - possible)),
                ]);
                r.space();
            }
            r.separator();
            r.space();
            r.line(Heading, "EXPLORE FLOOR");
            r.space();
            r.para(
                Body,
                "One wick can end a margin loan. Floor gives you time to repay. \
                 Default still puts the lot at risk.",
            );
            r.space();
            r.line(Net, "Read the lightpaper and try the loan simulator.");
            r.space();
            r.line(Win, FLOOR);
        });
        self.end_note("Challenge a friend to the same daily puzzle.", ARCADE);
        self.controls = "[D] daily    [B] boards    [C] print card    [ENTER] menu".into();
    }

    pub(super) fn wide_card(&mut self, app: &App) {
        let playing = app.page == Page::Game;
        let daily = playing && app.daily;
        self.caption(
            "PRINTED TO TERMINAL",
            if playing {
                board_name(app)
            } else {
                "Wick Shift".into()
            },
            "GAME STILL RUNNING",
        );
        self.spread(None, |l, r| {
            l.space();
            l.space();
            l.section("YOUR CARD", "SPOILER-FREE");
            l.space();
            l.separator();
            l.space();
            for (i, line) in app.card_for(true).lines().enumerate() {
                if matches!(i, 2 | 3) {
                    l.space();
                }
                let ink = match i {
                    0 => Logo,
                    1 => Bright,
                    2 => Heading,
                    _ => Net,
                };
                l.line(ink, line);
            }
            l.space();
            l.separator();
            l.space();
            l.line(Body, "Select the text here or use terminal scrollback.");
            r.space();
            r.space();
            if daily {
                r.section("SAME PUZZLE", "SAME DATE");
            } else {
                r.section("PLAY AGAIN", "WICK SHIFT");
            }
            r.space();
            r.space();
            let explanation = if daily {
                "A friend can run the command on your card to play the same \
                 puzzle and closing bell."
            } else {
                "A friend can run the command on your card after installing Wick Shift."
            };
            r.para(Heading, explanation);
            r.space();
            r.space();
            r.para(
                Body,
                "The card leaves out your decisions, moves and final price.",
            );
            r.space();
            r.space();
            r.para(
                Win,
                "Your session is still open. Enter returns you to the game.",
            );
        });
        if daily {
            self.end_note("The date fixes the puzzle for everyone.", "DAILY   /   UTC");
        } else {
            self.end_note("The card is also in terminal scrollback.", "FLOOR ARCADE");
        }
        self.controls = "[ENTER] return    [Q] quit".into();
    }

    pub(super) fn wide_quit(&mut self, app: &App) {
        self.page(app, Demo::default());
        let height = self.height - 5;
        let top = (height - self.rows.len()) / 2;
        let mut scene = plot::Diagram::new(self.width, height);
        for (i, row) in self.rows.drain(..).enumerate() {
            let text: String = row.iter().map(|(_, text)| text.as_str()).collect();
            scene.label(0, top + i, Ghost, &text);
        }
        let unfinished = app.page == Page::Game && app.round.score().is_none();
        let name = if app.page == Page::Game {
            board_name(app)
        } else {
            "Wick Shift".into()
        };
        let title = " LEAVE THE ARCADE? ";
        let x = (self.width - 64) / 2;
        let y = (height - 13) / 2;
        scene.label(x, y, Net, &format!("┌{}┐", "─".repeat(62)));
        for i in 1..12 {
            scene.label(x, y + i, Net, &format!("│{}│", " ".repeat(62)));
        }
        scene.label(x, y + 12, Net, &format!("└{}┘", "─".repeat(62)));
        scene.label(x + 32 - title.len() / 2, y + 2, Selected, title);
        let question = if unfinished {
            "Your unfinished round will be lost."
        } else {
            "End this session and return to the terminal?"
        };
        let saved = if app.warning.is_some() {
            "Check your save warning before leaving."
        } else {
            "Your saved stars will stay on this device."
        };
        for (row, ink, text) in [
            (4, Heading, name.as_str()),
            (6, Bright, question),
            (7, Net, saved),
            (10, Heading, "[Y / ENTER] Quit       [N / ESC] Stay"),
        ] {
            scene.label(x + 32 - text.len() / 2, y + row, ink, text);
        }
        self.rows.extend(scene.rows());
        self.controls.clear();
    }
}

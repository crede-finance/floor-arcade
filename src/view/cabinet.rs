//! Wide menu and campaign map. The two panes share a row budget so that a
//! change of selection never shifts the controls or the other board names.
use super::{App, Demo, FLOOR, Ink::*, Sheet, aligned};
use crate::app::MenuChoice;
use floor_engine::{Desk, LEVELS, Level, Puzzle, Role};

const ROLES: [Role; 3] = [Role::Borrower, Role::Trader, Role::Lender];

pub(super) fn stars(n: u8) -> String {
    [1, 2, 3].map(|i| if i <= n { "*" } else { "·" }).join(" ")
}

fn count(app: &App, filter: Option<Role>) -> (usize, usize) {
    LEVELS
        .iter()
        .zip(app.progress.campaign)
        .filter(|(level, _)| filter.is_none_or(|role| level.role() == role))
        .fold((0, 0), |(done, total), (_, score)| {
            (done + usize::from(score > 0), total + 1)
        })
}

impl Sheet {
    pub(super) fn wide_home(&mut self, app: &App, demo: Demo, daily_stars: u8, music: &str) {
        let choice = app.menu_choice();
        if self.height >= 25 {
            let tag = "    One bad low. A whole rebound gone.    ";
            let sides = self.width - tag.len();
            self.rows.push(vec![
                (Ghost, "─".repeat(sides / 2)),
                (Heading, tag.into()),
                (Ghost, "─".repeat(sides.div_ceil(2))),
            ]);
        }
        self.space_at(27);
        // Reserve the progress strip and its rule before spacing the choices.
        let footer = 1 + usize::from(self.height >= 26) + usize::from(self.height >= 30);
        let height = (self.remaining() - footer).min(14);
        self.columns(43, height, |left, right| {
            left.game_choices(app, daily_stars);
            match choice {
                MenuChoice::Practice => right.practice_demo(demo),
                MenuChoice::Continue(level) => right.home_brief(&level.board(0), false),
                MenuChoice::Bounce => right.home_brief(&Level::Bounce.board(0), false),
                MenuChoice::Boards => right.roles(app),
                MenuChoice::Daily => right.home_brief(&app.daily_board(), true),
            }
        });
        self.space_at(30);
        if self.height >= 26 {
            self.separator();
        }
        let (solved, total) = count(app, None);
        let mut row = vec![(Net, "CAMPAIGN   ".into())];
        row.extend(app.progress.campaign.map(|n| {
            if n > 0 {
                (Up, "█ ".into())
            } else {
                (Dim, "░ ".into())
            }
        }));
        row.extend(aligned(
            self.width - 11 - 2 * total,
            (Heading, format!("  {solved} / {total} solved")),
            (Net, FLOOR.into()),
        ));
        self.rows.push(row);
        let action = match choice {
            MenuChoice::Practice => "start practice",
            MenuChoice::Continue(_) if app.progress.complete() => "play again",
            MenuChoice::Continue(_) => "continue",
            MenuChoice::Bounce => "play board 01",
            MenuChoice::Boards => "browse boards",
            MenuChoice::Daily => "play daily",
        };
        self.controls =
            format!("[↑↓] choose   [ENTER] {action}   [P] practice   [J] music {music}");
    }

    fn game_choices(&mut self, app: &App, daily_stars: u8) {
        self.split((Selected, " SELECT GAME ".into()), (Net, "↑ ↓".into()));
        let first = if app.progress.total() == 0 {
            (
                "LEARN TO PLAY",
                "Save a loan in three days.".to_owned(),
                "[P]",
            )
        } else {
            let next = app.next_level();
            let title = if app.progress.complete() {
                "PLAY AGAIN"
            } else {
                "CONTINUE"
            };
            (
                title,
                format!("{:02}  {}", next.number().unwrap(), next.title()),
                "",
            )
        };
        let items = [
            first,
            ("STEAL THE BOUNCE", "Play the villain.".into(), "[1]"),
            (
                "PICK A BOARD",
                format!("{} puzzles across three roles.", LEVELS.len()),
                "[B]",
            ),
            ("DAILY CHALLENGE", format!("{} UTC", app.day), "[D]"),
        ];
        for (i, (title, detail, key)) in items.into_iter().enumerate() {
            if i > 0 || self.height >= 13 {
                self.space();
            }
            let active = app.menu_index == i;
            let arrow = if active { "▸" } else { " " };
            self.line(
                if active { Selected } else { Heading },
                format!(" {arrow}  {title:<n$}{key:>3}  ", n = self.width - 9),
            );
            let score = if i == 3 {
                format!("{}  ", stars(daily_stars))
            } else {
                String::new()
            };
            self.split(
                (if active { Bright } else { Net }, format!("    {detail}")),
                (Net, score),
            );
        }
    }

    fn roles(&mut self, app: &App) {
        self.split(
            (Selected, " BOARD SELECT ".into()),
            (Net, format!("{} PUZZLES", LEVELS.len())),
        );
        self.space_at(13);
        self.line(Heading, "Whose side are you on?");
        self.space_at(14);
        for role in ROLES {
            let (done, total) = count(app, Some(role));
            self.split(
                (Heading, role.name().into()),
                (Net, format!("{total:02} BOARDS")),
            );
            let goal = match role {
                Role::Borrower => "Keep every low above the sale line.",
                Role::Trader => "Force a sale or wipe out the surplus.",
                Role::Lender | Role::Dealer => "Price a loan, bid or decide to fund.",
            };
            self.split(
                (Body, goal.into()),
                (Net, format!("{done} / {total} solved")),
            );
            self.space();
        }
        self.line(Bright, "[TAB] cycles roles in the board list.");
    }

    pub(super) fn wide_boards(&mut self, app: &App, selected: usize) {
        let mut tabs = vec![(Selected, " BOARD SELECT ".into())];
        let filters = std::iter::once(None).chain(ROLES.map(Some));
        for (role, gap) in filters.zip([6, 2, 5, 4]) {
            let (_, n) = count(app, role);
            tabs.push((Body, " ".repeat(gap)));
            let label = role.map_or("ALL", Role::name);
            tabs.push((
                if app.filter == role { Selected } else { Net },
                format!(" {label} ({n}) "),
            ));
        }
        let used: usize = tabs.iter().map(|(_, s)| s.len()).sum();
        tabs.push((
            Heading,
            format!("{:>w$}", "[TAB] role", w = self.width - used),
        ));
        self.rows.push(tabs);
        self.separator();
        self.space_at(30);
        let level = LEVELS[selected];
        let board = level.board(0);
        self.columns(52, self.remaining().min(22), |left, right| {
            left.board_map(app, selected);
            left.board_footer();
            let (done, total) = count(app, app.filter);
            left.split(
                (Heading, app.filter.map_or("CAMPAIGN", Role::name).into()),
                (Net, format!("{done} / {total} SOLVED")),
            );
            left.space_at(19);
            let efficiency = match board.puzzle {
                Puzzle::Path(_) => "Lowest cost, then fewest swaps.",
                Puzzle::Decision(Desk::Headroom) => "Minimize cost at the cash target.",
                Puzzle::Decision(_) => "Make the best decision for the goal.",
            };
            for (i, text) in [
                "Solve the puzzle.",
                efficiency,
                "Do both on your first try without a hint.",
            ]
            .into_iter()
            .enumerate()
            {
                left.rows.push(vec![
                    (Logo, stars(i as u8 + 1)),
                    (if i == 0 { Body } else { Net }, format!("   {text}")),
                ]);
            }
            right.board_brief(&board);
        });
        self.controls = format!(
            "[↑↓] select   [ENTER] play {}   [TAB] role   [ESC] menu",
            level.title()
        );
    }

    fn board_map(&mut self, app: &App, selected: usize) {
        let name = (self.width - 52) / 2 + 20;
        let role = self.width - name - 14;
        self.line(
            Net,
            format!("   NO.  {:<name$}{:<role$}BEST", "PUZZLE", "ROLE"),
        );
        self.space_at(18);
        for (i, level) in LEVELS.into_iter().enumerate() {
            let score = app.progress.campaign[i];
            let muted = app.filter.is_some_and(|r| r != level.role());
            let active = i == selected;
            let ink = |normal| {
                if active {
                    Selected
                } else if muted {
                    Ghost
                } else {
                    normal
                }
            };
            // Monochrome terminals still need to distinguish skipped boards.
            let marker = if active {
                "▸"
            } else if muted && app.theme.is_none() {
                "-"
            } else {
                " "
            };
            self.rows.push(vec![
                (ink(Net), format!(" {marker} {:02}   ", i + 1)),
                (ink(Heading), format!("{:<name$}", level.title())),
                (ink(Net), format!("{:<role$}", level.role().name())),
                (
                    ink(if score > 0 { Logo } else { Dim }),
                    format!("{} ", stars(score)),
                ),
            ]);
        }
    }

    /// Keep the bottom two sections level even if a goal wraps. At 24 lines
    /// the stars and the player's move take precedence over the separator.
    pub(super) fn board_footer(&mut self) {
        let reserved = 4
            + usize::from(self.height >= 19)
            + usize::from(self.height >= 20)
            + usize::from(self.height >= 22);
        self.pad_to(self.height - reserved);
        if self.height >= 20 {
            self.separator();
        }
        self.space_at(22);
    }

    pub(super) fn pad_to(&mut self, row: usize) {
        debug_assert!(
            self.rows.len() <= row,
            "needed {} rows before {row}",
            self.rows.len()
        );
        while self.rows.len() < row {
            self.space();
        }
    }
}

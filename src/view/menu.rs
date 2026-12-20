//! The cabinet marquee is a tiny bitmap alphabet. Stretch pixels horizontally in
//! wider panes without changing the amount of vertical space reserved for the menu.
use super::{App, Demo, FLOOR, Ink::*, Sheet, WIDE};
use floor_engine::{Desk, LEVELS, Puzzle};

// Five-bit rows. On a tall terminal cell, a seven-row bitmap would look pinched.
const LOGO: [[u8; 5]; 10] = [
    [17, 17, 21, 21, 10],
    [31, 4, 4, 4, 31],
    [15, 16, 16, 16, 15],
    [17, 18, 28, 18, 17],
    [0; 5],
    [15, 16, 14, 1, 30],
    [17, 17, 31, 17, 17],
    [31, 4, 4, 4, 31],
    [31, 16, 30, 16, 16],
    [31, 4, 4, 4, 4],
];

impl Sheet {
    pub(super) fn home(&mut self, app: &App, demo: Demo) {
        self.rows
            .extend(floor_arcade::display::marquee(self.width, &LOGO, None));
        let music = if app.muted {
            "muted"
        } else if app.music {
            "on"
        } else {
            "off"
        };
        let daily_stars = app
            .progress
            .daily
            .get(&app.day.to_string())
            .copied()
            .unwrap_or_default();
        if self.width >= WIDE {
            self.wide_home(app, demo, daily_stars, music);
            return;
        }
        if self.height >= 30 {
            self.space();
        }
        self.gap();
        self.center(Heading, "One bad low. A whole rebound gone.");
        self.center(
            Dim,
            "Swap days. Test loans. Play both sides of the auction.",
        );
        self.space();
        let width = (self.width - 2).clamp(54, 72);
        let indent = " ".repeat((self.width - width - 2) / 2);
        self.line(
            Dim,
            format!("{indent}┌─ SELECT GAME {}┐", "─".repeat(width - 14)),
        );
        let first = if app.progress.total() == 0 {
            ("LEARN TO PLAY", "Save a loan in 3 days")
        } else if app.progress.complete() {
            ("PLAY AGAIN", LEVELS[0].title())
        } else {
            ("CONTINUE", app.next_level().title())
        };
        let daily = format!("{} UTC   {daily_stars}/3", app.day);
        let items = [
            first,
            ("STEAL THE BOUNCE", "Play the villain"),
            ("PICK A BOARD", "12 puzzles / 3 roles"),
            ("DAILY CHALLENGE", daily.as_str()),
        ];
        for (i, (title, detail)) in items.iter().enumerate() {
            let active = i == app.menu_index;
            let arrow = if active { ">" } else { " " };
            let text = format!(" {arrow}  {title:<19}{detail:>n$}  ", n = width - 25);
            self.rows.push(vec![
                (Dim, format!("{indent}│")),
                (if active { Selected } else { Body }, text),
                (Dim, "│".into()),
            ]);
        }
        self.line(Dim, format!("{indent}└{}┘", "─".repeat(width)));
        self.gap();
        self.center(Net, FLOOR);
        self.controls = format!("[↑↓] choose   [ENTER] play   [P] practice   [J] music {music}");
    }

    pub(super) fn boards(&mut self, app: &App, selected: usize) {
        if self.width >= WIDE {
            self.wide_boards(app, selected);
            return;
        }
        self.rule(
            app.filter
                .map_or("ALL 12 PUZZLES   /   TAB FILTERS BY ROLE", |role| {
                    role.name()
                }),
        );
        self.gap();
        for (i, &level) in LEVELS
            .iter()
            .enumerate()
            .filter(|(_, l)| app.filter.is_none_or(|r| l.role() == r))
        {
            let marker = if i == selected { ">" } else { " " };
            let stars = app.progress.campaign[i] as usize;
            let role = level.role().name();
            self.choice(
                i == selected,
                format!(
                    " {marker} {:02}   {:<18}  {role:<n$} {}{} ",
                    i + 1,
                    level.title(),
                    "*".repeat(stars),
                    "·".repeat(3 - stars),
                    n = self.width - 33
                ),
            );
        }
        self.gap();
        let board = LEVELS[selected].board(0);
        let task = match &board.puzzle {
            Puzzle::Path(tape) => {
                let action = if tape.loans.len() > 1 {
                    "Lock a strike, then swap"
                } else {
                    "Swap"
                };
                let count = if tape.max_swaps == 1 {
                    "one pair of days"
                } else {
                    "up to two pairs of days"
                };
                format!("{action} {count}.")
            }
            Puzzle::Decision(desk) => match desk {
                Desk::Storm | Desk::Surplus => "Bid for the entire lot in a Dutch auction.",
                Desk::BuyBack => "Choose whether to repay, walk away or bid.",
                Desk::Headroom => "Compare three quotes for the entire position.",
                Desk::Credit => "Choose which borrower the vault should fund.",
            }
            .into(),
        };
        self.goal(board.objective);
        self.line(Body, task);
        if self.remaining() >= 4 {
            self.gap();
            self.para(Net, board.brief);
        }
        self.controls = "[TAB] role   [↑↓] select   [ENTER] play   [ESC] menu".into();
    }
}

//! One view of each decision, stacked at 64 columns and side by side
//! from 120 columns. A resize only moves rows, never the active choice.
mod desk;
mod guide;
mod practice;

use super::app::{App, Overlay, Page, Turn, best, bid_name, exit_name};
use floor_arcade::{
    display::{self, Frame, Row, WIDE, aligned, marquee, usd},
    sound::Sound,
    theme::{Ink, Ink::*},
};
use floor_engine::{
    Money,
    last_bid::{CASH, Exit, Fills, LateRecovery, MARGIN, Position, Receipt, SHIFTS, Shift},
};

const LOGO: [[u8; 5]; 8] = [
    [16, 16, 16, 16, 31],
    [14, 17, 31, 17, 17],
    [15, 16, 14, 1, 30],
    [31, 4, 4, 4, 4],
    [0; 5],
    [30, 17, 30, 17, 30],
    [31, 4, 4, 4, 31],
    [30, 17, 17, 17, 30],
];

fn signed(amount: Money) -> String {
    if amount > Money::ZERO {
        format!("+{}", usd(amount))
    } else {
        usd(amount)
    }
}

struct Panel {
    width: usize,
    roomy: bool,
    rows: Vec<Row>,
}

impl Panel {
    fn new(width: usize, roomy: bool) -> Self {
        Self {
            width,
            roomy,
            rows: Vec::new(),
        }
    }
    fn line(&mut self, ink: Ink, text: impl Into<String>) {
        self.rows.push(vec![(ink, text.into())]);
    }
    fn center(&mut self, ink: Ink, text: &str) {
        self.line(ink, format!("{text:^width$}", width = self.width));
    }
    fn blank(&mut self) {
        self.rows.push(vec![]);
    }
    fn gap(&mut self) {
        if self.roomy {
            self.blank();
        }
    }
    fn rule(&mut self, name: &str) {
        self.rows.push(vec![
            (Heading, format!(" {name} ")),
            (
                Ghost,
                "─".repeat(self.width.saturating_sub(name.chars().count() + 2)),
            ),
        ]);
    }
    fn pair(&mut self, label: impl Into<String>, ink: Ink, value: impl Into<String>) {
        self.rows.push(aligned(
            self.width,
            (Body, label.into()),
            (ink, value.into()),
        ));
    }
    fn total(&mut self, label: &str, value: Money) {
        let ink = if value < Money::ZERO { Alert } else { Win };
        self.rows.push(aligned(
            self.width,
            (Selected, format!(" {label} ")),
            (ink, signed(value)),
        ));
    }
    fn choice(&mut self, selected: bool, text: impl AsRef<str>) {
        let (ink, arrow) = if selected {
            (Selected, "▸")
        } else {
            (Body, " ")
        };
        self.line(
            ink,
            format!(" {arrow} {:<w$} ", text.as_ref(), w = self.width - 4),
        );
    }
    fn para(&mut self, ink: Ink, text: &str) {
        display::paragraph(&mut self.rows, self.width, ink, text);
    }

    fn pair_panels(&mut self, draw: impl FnOnce(&mut Panel, &mut Panel)) {
        let wide = self.width >= WIDE;
        let width = if wide {
            (self.width - 5) / 2
        } else {
            self.width
        };
        let mut left = Self::new(width, self.roomy || wide);
        let mut right = Self::new(
            if wide { self.width - 5 - width } else { width },
            self.roomy || wide,
        );
        draw(&mut left, &mut right);
        if !wide {
            self.rows.extend(left.rows);
            self.blank();
            self.rows.extend(right.rows);
            return;
        }
        display::join(&mut self.rows, width, 5, left.rows, right.rows);
    }

    fn home(&mut self, app: &App) -> String {
        self.rows.extend(marquee(self.width, &LOGO, None));
        self.center(Bright, "Win the auction. Can you afford the next one?");
        self.blank();
        let wide = self.width >= WIDE;
        self.pair_panels(|menu, preview| {
            menu.rule("SELECT A SHIFT");
            menu.gap();
            menu.choice(app.menu == 0, "P   Five more?           Practice");
            for shift in SHIFTS {
                let score = best(&app.profile, shift);
                let record = score.map_or_else(|| "---".to_owned(), signed);
                let cleared = score.is_some_and(|n| n >= shift.target());
                menu.choice(
                    app.menu == shift.number(),
                    format!(
                        "{}   {:<17} {:>10}  {}",
                        shift.number(),
                        shift.title(),
                        record,
                        if cleared { "*" } else { " " }
                    ),
                );
            }
            if wide {
                preview.rule(if app.menu == 0 {
                    "PRACTICE   /   RECORDED QUOTES"
                } else {
                    "SOLO OR TWO PLAYERS   /   SIM"
                });
                preview.blank();
            }
            if app.menu == 0 {
                preview.para(Heading, "You paid 97% of a spot bid for 20 wNVDAx.");
                preview.para(
                    Body,
                    "Split the sale or use a single route. A second lot is on the way.",
                );
            } else {
                let shift = SHIFTS[app.menu - 1];
                preview.pair("Opening cash", Bright, usd(CASH));
                preview.pair("Target in both endings", Win, usd(shift.target()));
                preview.para(Body, &shift.outlook(0));
            }
        });
        self.gap();
        self.center(
            Net,
            &format!(
                "[1-3] solo    [D] duel on shift {}    [?] rules",
                app.menu.max(1)
            ),
        );
        format!(
            "↑↓ choose   Enter play   P practice   J music {}",
            if app.music && !app.muted { "on" } else { "off" }
        )
    }

    fn page(&mut self, app: &App) -> String {
        match app.page {
            Page::Home => self.home(app),
            Page::Route(route) => self.route(route),
            Page::Extra(route, buy) => self.extra(route, buy),
            Page::Ticket(route, buy) => self.ticket(route, buy),
            Page::Bids { active, bids } => self.reserve(app.shift, active, bids),
            Page::Inventory(fills, exit) => self.inventory(fills, exit),
            Page::Late(position, buy) => self.late(position, buy),
            Page::Handoff => {
                self.center(Selected, " PLAYER ONE LOCKED ");
                self.blank();
                self.center(Heading, "Pass the keyboard to player two.");
                self.center(Body, "Same cash. Same bids to beat. Scores stay hidden.");
                "Enter start player two    Esc abandon duel".into()
            }
            Page::Result(last) => self.receipt(app, last),
        }
    }
}

pub fn screen(app: &App, sound: &Sound, width: usize, height: usize) -> Frame {
    let mut panel = Panel::new(width.min(156), height >= 30);
    let controls = match app.overlay {
        Some(overlay) => panel.dialog(app, overlay),
        None => panel.page(app),
    };
    let status = sound.status();
    let name = match app.page {
        Page::Home => {
            let cleared = SHIFTS
                .into_iter()
                .filter(|&s| best(&app.profile, s).is_some_and(|n| n >= s.target()))
                .count();
            format!("{cleared}/{} *", SHIFTS.len())
        }
        p if p.practice() => "PRACTICE".into(),
        _ => format!(
            "LB-{:02} {}",
            app.shift.number(),
            match (&app.turn, app.page) {
                (Turn::Solo, _) => "SOLO",
                (Turn::First, _) => "P1",
                (Turn::Second(_), Page::Result(_)) => "DUEL",
                (Turn::Second(_), _) => "P2",
            }
        ),
    };
    let head = " FLOOR ARCADE  /  LAST BID";
    let tail = format!("{name}   SIM   S {status} ");
    let theme = app.theme.map_or("COLOR", |t| t.label());
    let footer = match app.warning {
        Some(warning) => (Alert, warning.to_owned()),
        None if app.quitting() => (Dim, String::new()),
        None if app.overlay.is_some() || app.page == Page::Home => {
            (Dim, format!("T {theme:<9}  S audio   Q quit"))
        }
        None => {
            let hint = if app.page.hintable() { "H hint   " } else { "" };
            (
                Dim,
                format!("T {theme:<9}  S audio   ? guide   {hint}M menu   Q quit"),
            )
        }
    };
    if panel.width < width {
        for row in &mut panel.rows {
            row.insert(0, (Body, " ".repeat((width - panel.width) / 2)));
        }
    }
    Frame {
        header: vec![(Title, format!("{head}{tail:>w$}", w = width - head.len()))],
        rows: panel.rows,
        controls,
        footer: vec![footer],
    }
}

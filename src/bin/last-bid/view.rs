//! One view of each decision, stacked at 64 columns and side by side
//! from 120 columns. A resize only moves rows, never the active choice.
mod desk;
mod guide;
mod hypercore;
mod practice;

use super::app::{App, Overlay, Page, Turn, bid_name, exit_name};
use floor_arcade::{
    PlayerRole,
    display::{self, Frame, RoleHeader, Row, Scenario, WIDE, aligned, usd},
    sound::Sound,
    theme::{Ink, Ink::*},
};
use floor_engine::{
    Money,
    last_bid::{CASH, Exit, Fills, LateRecovery, MARGIN, Position, Receipt, SHIFTS, Shift},
};

const AUCTION: &str = "The price falls. Whoever accepts first buys the whole lot.";
const PRACTICE_SOURCE: &str =
    "Recorded pool quotes on Elysium. Unverified spot bid on HyperCore. Simulated purchase.";
const PRACTICE: Scenario = Scenario::new(PlayerRole::Dealer, "Practice on Elysium pools.");

fn profit(amount: Money) -> String {
    if amount < Money::ZERO {
        format!("a loss of {}", usd(Money::ZERO - amount))
    } else {
        format!("a profit of {}", usd(amount))
    }
}
fn signed(amount: Money) -> String {
    if amount > Money::ZERO {
        format!("+{}", usd(amount))
    } else {
        usd(amount)
    }
}

fn short_by(amount: Money) -> String {
    format!("Need {} more", usd(amount))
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
    fn scenario(&mut self, scenario: Scenario) {
        self.rows.push(scenario.row());
        self.gap();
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
    fn disabled(&mut self, label: impl AsRef<str>, reason: impl Into<String>) {
        self.rows.push(aligned(
            self.width,
            (Dim, format!(" × {}", label.as_ref())),
            (Net, reason.into()),
        ));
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

    fn page(&mut self, app: &App) -> String {
        match app.page {
            Page::Home => {
                self.center(Heading, "LAST BID   /   DEALER");
                self.para(
                    Body,
                    "Choose a shift and buy lots for resale. Enter starts the warm-up.",
                );
                "Enter warm-up   1-3 shift   Q quit".into()
            }
            Page::Setup(terms) => self.setup(terms),
            Page::Dealer(desk, bid, route) => self.dealer(desk, bid, route),
            Page::Route(route) => self.route(route),
            Page::Extra(route, buy) => self.extra(route, buy),
            Page::Ticket(route, buy) => self.ticket(route, buy),
            Page::Bids { active, bids } => self.bids(app, active, bids),
            Page::Inventory(fills, exit) => self.inventory(app, fills, exit),
            Page::Late(position, buy) => self.late(position, buy),
            Page::Handoff => {
                self.center(Selected, " PLAYER ONE LOCKED ");
                self.blank();
                self.center(Heading, "Pass the keyboard to player two.");
                self.center(Body, "Same cash and rivals. Scores stay hidden.");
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
    if app.overlay.is_none() && app.page.hintable() && app.hints > 0 {
        panel.para(
            Heading,
            &format!("HINT {}   {}", app.hints, guide::hint(app)),
        );
    }
    let status = sound.status();
    let name = match app.page {
        Page::Home => {
            let cleared = app.profile.cleared(app.code);
            format!("{cleared}/{} *  ELYSIUM", SHIFTS.len())
        }
        Page::Setup(_) | Page::Dealer(..) => "HYPERCORE".into(),
        p if p.practice() => "WARM-UP".into(),
        _ => format!(
            "R{} {} ELYSIUM",
            app.shift.number(),
            match (&app.turn, app.page) {
                (Turn::Solo, _) => "SOLO",
                (Turn::First, _) => "P1",
                (Turn::Second(_), Page::Result(_)) => "DUEL",
                (Turn::Second(_), _) => "P2",
            }
        ),
    };
    let role = app.displayed_role();
    let tail = if app.page == Page::Home {
        format!("{name}   SIM   S {status} ")
    } else {
        format!("{name}  SIM  J {}  S {status} ", app.music.label())
    };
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
        header: role.header(width, "LAST BID", tail, format!("{name} SIM {status}")),
        rows: panel.rows,
        controls,
        footer: vec![footer],
    }
}

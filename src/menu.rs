//! Navigation order is independent of the historical save slots.
use crate::{
    app::App,
    dealer::app::{App as Dealer, best},
    progress::Progress,
};
use Game::*;
use floor_arcade::{
    display::{Frame, RoleHeader, aligned, paragraph, usd},
    theme::Ink::*,
};
use floor_engine::{
    Level::{self, *},
    Role::{self, *},
    last_bid::{SHIFTS, Shift},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    Wick(Level),
    Warm,
    Round(Shift),
    Hyper,
    Duel,
    Daily,
}

pub const GROUPS: [Role; 4] = [Borrower, DealerRole, Lender, Trader];
use Role::Dealer as DealerRole;
pub fn games(role: Role) -> &'static [Game] {
    match role {
        Borrower => &[
            Wick(Practice),
            Wick(Gap),
            Wick(Double),
            Wick(Headroom),
            Wick(Squeeze),
            Wick(House),
            Wick(Futures),
            Wick(Bell),
            Wick(BuyBack),
        ],
        DealerRole => &[
            Warm,
            Round(SHIFTS[0]),
            Round(SHIFTS[1]),
            Round(SHIFTS[2]),
            Hyper,
            Duel,
        ],
        Lender => &[Wick(Surplus), Wick(Storm), Wick(Credit)],
        Trader => &[Wick(Bounce)],
    }
}
fn goal(role: Role) -> &'static str {
    match role {
        Borrower => "Get cash for your stock without losing it.",
        DealerRole => "Buy stock after a missed repayment. Sell it for more.",
        Lender => "Get back what you lent.",
        Trader => "Bet against an ordinary loan outside Floor.",
    }
}
fn label(role: Role) -> &'static str {
    if role == Trader { "EXTRA" } else { role.name() }
}
pub fn catalog() -> impl Iterator<Item = Game> {
    GROUPS
        .into_iter()
        .flat_map(|role| games(role).iter().copied())
        .chain([Daily])
}
impl Game {
    pub fn role(self) -> Role {
        match self {
            Wick(l) => l.role(),
            Daily => Borrower,
            _ => DealerRole,
        }
    }
    pub fn title(self) -> String {
        match self {
            Wick(l) => l.title().into(),
            Daily => "Daily puzzle".into(),
            Warm => "Warm-up".into(),
            Hyper => "Four auctions (HyperCore)".into(),
            Duel => "Two players".into(),
            Round(s) => format!("Round {}   {}", s.number(), s.title()),
        }
    }
    pub fn slug(self) -> String {
        match self {
            Wick(l) => l.slug(),
            Daily => "daily".into(),
            Warm => "warm-up".into(),
            Hyper => "hypercore".into(),
            Duel => "two-players".into(),
            Round(s) => format!("last-bid-{}", s.number()),
        }
    }
    pub fn goal(self) -> String {
        match self {
            Wick(l) => l.board(0).objective.into(),
            Daily => "Choose protection and swap days.".into(),
            Warm => "Sell your 20 tokens for as much as possible.".into(),
            Hyper => format!(
                "Earn {} across four auctions.",
                usd(floor_engine::last_bid::hypercore::TARGET)
            ),
            Duel => "Share a keyboard. Beat the other dealer's score.".into(),
            Round(s) => format!("Earn {} or more in both endings.", usd(s.target())),
        }
    }
    pub fn next(self) -> Option<Game> {
        if matches!(self, Daily | Duel | Wick(Bounce | Credit)) {
            return None;
        }
        catalog()
            .skip_while(|&g| g != self)
            .nth(1)
            .filter(|&g| g != Duel)
            .or_else(|| (self == Hyper).then_some(Wick(Surplus)))
    }
    pub fn index(self) -> usize {
        games(self.role())
            .iter()
            .position(|&g| g == self)
            .unwrap_or_default()
    }
}
pub fn stars(p: &Progress, l: Level) -> u8 {
    l.number().map_or(0, |n| p.campaign[n - 1])
}
#[derive(Default)]
pub struct Menu {
    pub row: usize,
    pub group: Option<Role>,
    pub choice: usize,
    pub switch: Option<(Game, bool)>,
    pub previous: Option<Role>,
    pub quit: bool,
    pub abandon_to_menu: bool,
}
impl Menu {
    pub fn resume(&self, a: &App, b: &Dealer) -> Game {
        catalog()
            .find(|&game| match game {
                Wick(Practice) => !a.progress.practiced && a.progress.total() == 0,
                Wick(Bounce) => false,
                Wick(l) => stars(&a.progress, l) == 0,
                Warm => !b.profile.warmed_up && b.profile.best_micros.iter().all(Option::is_none),
                Hyper => !b.profile.finished_hyper,
                Round(s) => best(&b.profile, 0, s).is_none_or(|v| v < s.target()),
                _ => false,
            })
            .unwrap_or(Daily)
    }
    pub fn focus(&mut self, game: Game) {
        self.group = (game != Daily).then(|| game.role());
        self.row = self
            .group
            .map_or(5, |r| GROUPS.iter().position(|&g| g == r).unwrap() + 1);
        self.choice = game.index();
    }
    pub fn frame(&self, a: &App, b: &Dealer, width: usize, height: usize) -> Frame {
        let mut f = Frame {
            header: aligned(
                width,
                (Title, " FLOOR ARCADE ".into()),
                (Net, "SIMULATED, NO REAL MONEY ".into()),
            ),
            controls: "↑↓ choose   Enter play   Esc back   M menu".into(),
            footer: vec![(
                Dim,
                format!(
                    "T theme   S sound {}   J music {}   Q quit",
                    if a.muted { "off" } else { "on" },
                    a.music.label()
                ),
            )],
            ..Default::default()
        };
        if let Some(w) = a.warning.as_deref().or(b.warning) {
            f.footer = vec![(Alert, w.into())]
        }
        let rows = &mut f.rows;
        if self.quit {
            rows.push(vec![(Alert, "Quit Floor Arcade?".into())]);
            f.controls = "Y or Enter quit    N or Esc stay".into();
            return f;
        }
        if let Some((game, _)) = self.switch {
            rows.push(game.role().change(width));
            rows.push(vec![]);
            if let Some(r) = self.previous {
                rows.push(vec![(Body, format!("You played as the {}.", r.name()))]);
            }
            paragraph(
                rows,
                width,
                Heading,
                &format!("Next, be the {}. {}", game.role().name(), goal(game.role())),
            );
            rows.push(vec![]);
            rows.push(vec![(Bright, game.title())]);
            paragraph(rows, width, Body, &game.goal());
            f.controls = "Enter start    Esc back    M menu".into();
            return f;
        }
        let item = |on: bool, text: String| {
            vec![(
                if on { Selected } else { Body },
                format!(" {} {text}", if on { "▸" } else { " " }),
            )]
        };
        if let Some(role) = self.group {
            let tag = match role {
                DealerRole => "Last Bid / Floor Dealer",
                Trader => "Wick Shift / outside Floor",
                _ => "Wick Shift / Floor",
            };
            rows.push(aligned(
                width,
                (Player(role), role.name().into()),
                (Dim, tag.into()),
            ));
            paragraph(rows, width, Heading, goal(role));
            rows.push(vec![]);
            for (i, &game) in games(role).iter().enumerate() {
                let record = match game {
                    Wick(Practice) => "practice".into(),
                    Wick(l) => format!("{}/3 *", stars(&a.progress, l)),
                    Round(s) => best(&b.profile, b.code, s).map_or_else(
                        || "unplayed".into(),
                        |v| format!("best {} {}", usd(v), if v >= s.target() { "*" } else { "" }),
                    ),
                    _ => String::new(),
                };
                rows.push(item(
                    self.choice == i,
                    format!("[{}] {:<30} {record}", i + 1, game.title()),
                ));
            }
            rows.push(vec![]);
            let selected = games(role)[self.choice];
            paragraph(rows, width, Bright, &format!("GOAL   {}", selected.goal()));
            if role == DealerRole {
                rows.push(vec![]);
                rows.push(vec![(
                    Net,
                    format!(
                        "N market {:04}   0 original    D duel on selected round",
                        b.code
                    ),
                )]);
                rows.push(vec![(
                    Body,
                    "Try the dealer simulator: floor.crede.finance".into(),
                )]);
            }
        } else {
            rows.push(vec![(
                Heading,
                "One loan, seen from each side. Who do you want to be?".into(),
            )]);
            rows.push(vec![]);
            let next = self.resume(a, b);
            let start = if next == Wick(Practice)
                && !b.profile.warmed_up
                && !b.profile.finished_hyper
                && b.profile.best_micros.iter().all(Option::is_none)
                && b.profile.markets.is_empty()
                && a.progress.daily.is_empty()
                && a.progress.runs.is_empty()
            {
                "START HERE"
            } else {
                "CONTINUE"
            };
            rows.push(item(
                self.row == 0,
                format!("{start:<11} {}  /  {}", next.title(), next.role().name()),
            ));
            for (i, role) in GROUPS.into_iter().enumerate() {
                rows.push(vec![]);
                let name = label(role);
                let text = if role == DealerRole {
                    "Buy after a missed payment. Sell for more."
                } else {
                    goal(role)
                };
                rows.push(item(self.row == i + 1, format!("{name:<11} {text}")));
                let info = if role == DealerRole {
                    format!(
                        "Warm-up, 3 rounds ({}/3 *), 4 auctions, 2 players",
                        b.profile.cleared(b.code)
                    )
                } else {
                    let scores: Vec<_> = games(role)
                        .iter()
                        .filter_map(|&g| {
                            if let Wick(l) = g
                                && l != Practice
                            {
                                Some(stars(&a.progress, l))
                            } else {
                                None
                            }
                        })
                        .collect();
                    format!(
                        "{}{} puzzle{}    {}/{} *",
                        if role == Borrower {
                            "First Steps + "
                        } else {
                            ""
                        },
                        scores.len(),
                        if scores.len() == 1 { "" } else { "s" },
                        scores.iter().sum::<u8>(),
                        3 * scores.len()
                    )
                };
                rows.push(vec![(Net, format!("              {info}"))]);
            }
            rows.push(vec![]);
            rows.push(item(
                self.row == 5,
                format!(
                    "TODAY       Daily puzzle / BORROWER   {}/3 *",
                    a.progress
                        .daily
                        .get(&a.day.to_string())
                        .copied()
                        .unwrap_or_default()
                ),
            ));
            f.controls = "↑↓ choose   Enter open   1-4 roles   5 daily".into();
        }
        if height >= 30 {
            rows.insert(0, vec![]);
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Arcade, Args,
        app::Key::{Char, Down, Enter, Escape},
        bid,
    };
    use clap::Parser;
    use floor_arcade::display;
    use time::macros::date;
    fn fresh() -> Arcade {
        Arcade {
            menu: Menu::default(),
            wick: App::new(date!(2026 - 12 - 15), Progress::default(), true),
            dealer: Dealer::new(Default::default()),
            active: None,
        }
    }
    fn check(a: &Arcade) {
        for (w, h) in [(62, 24), (76, 32), (111, 24), (112, 24), (124, 40)] {
            let f = a.menu.frame(&a.wick, &a.dealer, w, h);
            crate::assert_plain_words(
                &f.rows
                    .iter()
                    .flatten()
                    .map(|(_, x)| x.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            assert!(f.rows.len() <= h - 5);
            for row in f.rows.iter().chain([&f.header, &f.footer]) {
                let t = row.iter().map(|(_, x)| x.as_str()).collect::<String>();
                assert!(
                    display::ascii(&t).is_ascii() && display::row_width(row) <= w,
                    "{w} {t}"
                )
            }
            assert!(f.controls.chars().count() <= w);
        }
    }
    #[test]
    fn walk_every_role_and_game_once() {
        let mut seen = std::collections::BTreeSet::new();
        for (n, r) in GROUPS.into_iter().enumerate() {
            let mut a = fresh();
            check(&a);
            for _ in 0..=n {
                a.input(Down);
            }
            a.input(Enter);
            assert_eq!(a.menu.group, Some(r));
            for &g in games(r) {
                check(&a);
                a.input(Enter);
                assert_eq!(a.active, Some(g));
                assert!(seen.insert(g.slug()));
                assert_eq!(g.role(), r);
                assert_eq!(
                    if r == DealerRole {
                        a.dealer.displayed_role()
                    } else {
                        a.wick.displayed_role()
                    },
                    r
                );
                a.input(Escape);
                if a.dealer.overlay == Some(bid::Overlay::Abandon) {
                    a.input(Char('y'));
                }
                assert_eq!(a.menu.group, Some(r));
                a.input(Down);
            }
        }
        let mut a = fresh();
        a.input(Char('5'));
        assert_eq!(a.active, Some(Daily));
        assert_eq!(a.wick.displayed_role(), Borrower);
        seen.insert(Daily.slug());
        assert_eq!(seen.len(), 20);
    }
    #[test]
    fn resume_and_role_changes_follow_play_not_highlights() {
        let mut a = fresh();
        a.input(Enter);
        for key in [Char('1'), Char('2'), Enter, Char('m')] {
            a.input(key);
        }
        assert_eq!(a.menu.resume(&a.wick, &a.dealer), Wick(Gap));
        a.input(Char('2'));
        a.input(Enter);
        check(&a);
        assert_eq!(a.menu.switch, Some((Warm, false)));
        a.input(Enter);
        assert_eq!(a.active, Some(Warm));
        a.input(Char('m'));
        a.input(Char('3'));
        a.input(Enter);
        assert_eq!(a.menu.switch, Some((Wick(Surplus), false)));
        a.input(Enter);
        assert_eq!(a.wick.displayed_role(), Lender);
    }
    #[test]
    fn switching_roles_preserves_a_requested_duel() {
        let mut a = fresh();
        for key in [Enter, Char('m'), Char('2'), Down, Char('d'), Enter] {
            a.input(key);
        }
        assert_eq!(a.active, Some(Round(SHIFTS[0])));
        assert!(matches!(a.dealer.turn, bid::Turn::First));
    }
    #[test]
    fn old_scores_are_visible_under_the_new_roles() {
        let mut a = fresh();
        a.wick.progress =
            serde_json::from_str(r#"{"campaign":[3,0,0,0,0,2,0,1,0,0,0,0]}"#).unwrap();
        a.dealer.profile = serde_json::from_str(
            r#"{"best_micros":[38000000,null,null],"theme":"amber","muted":true}"#,
        )
        .unwrap();
        let show = |a: &Arcade| {
            a.menu
                .frame(&a.wick, &a.dealer, 62, 24)
                .rows
                .into_iter()
                .flatten()
                .map(|(_, text)| text)
                .collect::<String>()
        };
        let home = show(&a);
        assert!(
            home.contains("3/9 *") && home.contains("3/3 *") && home.contains("1/3 *"),
            "{home}"
        );
        a.input(Char('2'));
        assert!(show(&a).contains("best $38 *"));
        a.input(Escape);
        a.input(Char('3'));
        assert!(
            show(&a)
                .lines()
                .any(|r| r.contains("Perfect Storm") && r.contains("2/3 *"))
        );
    }
    #[test]
    fn reject_obsolete_flags_and_wrong_game_options() {
        for flag in [
            "--board 1",
            "--shift 1",
            "--hypercore",
            "--practice",
            "--save path",
            "--daily",
            "--date 2026-01-02",
            "first-steps --code 1",
            "warm-up --duel",
            "hypercore --date 2026-01-01",
            "last-bid-4",
        ] {
            if let Ok(args) =
                Args::try_parse_from(["floor-arcade"].into_iter().chain(flag.split_whitespace()))
            {
                assert!(args.selection().is_err(), "{flag}")
            }
        }
        for g in catalog() {
            let slug = g.slug();
            let args = Args::try_parse_from(["floor-arcade", &slug]).unwrap();
            assert_eq!(args.selection().unwrap(), Some(g));
        }
    }
}

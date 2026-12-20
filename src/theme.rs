use crate::PlayerRole;
use clap::ValueEnum;
use crossterm::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Amber,
    Bbs,
    Cga,
    Teletype,
    Phosphor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Player(PlayerRole),
    Title,
    Selected,
    Logo,
    Ghost,
    Heading,
    Body,
    Dim,
    Up,
    Down,
    Line,
    Net,
    Bright,
    Alert,
    Win,
}

pub struct Palette {
    theme: Theme,
    bg: u32,
    fg: u32,
    dim: u32,
    hd: u32,
    ttb: u32,
    ttf: u32,
    logo: u32,
    gh: u32,
    up: u32,
    dn: u32,
    liq: u32,
    net: u32,
    neton: u32,
    bad: u32,
    okc: u32,
}

impl Theme {
    pub fn next(self) -> Self {
        match self {
            Self::Amber => Self::Bbs,
            Self::Bbs => Self::Cga,
            Self::Cga => Self::Teletype,
            Self::Teletype => Self::Phosphor,
            Self::Phosphor => Self::Amber,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amber => "AMBER",
            Self::Bbs => "ANSI BBS",
            Self::Cga => "CGA NEON",
            Self::Teletype => "TELETYPE",
            Self::Phosphor => "PHOSPHOR",
        }
    }

    // Names mirror the mock's CSS tokens so palette drift can be checked in a test.
    pub fn palette(self) -> Palette {
        match self {
            Self::Amber => Palette {
                theme: self,
                bg: 0x140b00,
                fg: 0xffb000,
                dim: 0xa06c00,
                hd: 0xffd98a,
                ttb: 0xffb000,
                ttf: 0x140b00,
                logo: 0xffc233,
                gh: 0x553900,
                up: 0xffc64d,
                dn: 0xa87000,
                liq: 0xffe0a0,
                net: 0xc98a00,
                neton: 0xfff6e0,
                bad: 0xfff1cc,
                okc: 0xfff1cc,
            },
            Self::Bbs => Palette {
                theme: self,
                bg: 0x0000aa,
                fg: 0xd0d0d0,
                dim: 0x55c8c8,
                hd: 0xffff55,
                ttb: 0x00aaaa,
                ttf: 0x000000,
                logo: 0xffff55,
                gh: 0x5555ff,
                up: 0x55ff55,
                dn: 0xff7777,
                liq: 0xff5555,
                net: 0x55ffff,
                neton: 0xffff55,
                bad: 0xff7777,
                okc: 0x55ff55,
            },
            Self::Cga => Palette {
                theme: self,
                bg: 0x000000,
                fg: 0xffffff,
                dim: 0x00aaaa,
                hd: 0x55ffff,
                ttb: 0xff55ff,
                ttf: 0x000000,
                logo: 0xff55ff,
                gh: 0x006a6a,
                up: 0x55ffff,
                dn: 0xff55ff,
                liq: 0xff55ff,
                net: 0x55ffff,
                neton: 0xffffff,
                bad: 0xff55ff,
                okc: 0x55ffff,
            },
            Self::Teletype => Palette {
                theme: self,
                bg: 0xf3efe4,
                fg: 0x1d1d1b,
                dim: 0x7d7a6f,
                hd: 0x000000,
                ttb: 0x1d1d1b,
                ttf: 0xf3efe4,
                logo: 0x1d1d1b,
                gh: 0xc9c3b2,
                up: 0x1d1d1b,
                dn: 0x8a867a,
                liq: 0xc8102e,
                net: 0x1d1d1b,
                neton: 0xc8102e,
                bad: 0xc8102e,
                okc: 0x000000,
            },
            Self::Phosphor => Palette {
                theme: self,
                bg: 0x031a09,
                fg: 0x33ff66,
                dim: 0x1c9a3a,
                hd: 0xa4ffbd,
                ttb: 0x33ff66,
                ttf: 0x031a09,
                logo: 0x5cff86,
                gh: 0x0f5a22,
                up: 0x6dff94,
                dn: 0x1f9a42,
                liq: 0xb8ffca,
                net: 0x27b04b,
                neton: 0xeaffef,
                bad: 0xeaffef,
                okc: 0xd4ffe0,
            },
        }
    }
}

impl Palette {
    pub fn colors(&self, ink: Ink, indexed: bool) -> (Color, Color) {
        use Ink::*;
        let (fg, bg) = match ink {
            // Reuse the reference colors. Teletype has only three strong
            // foregrounds, so the role name is always visible as well.
            Player(role) => (
                match (self.theme, role) {
                    (Theme::Bbs, PlayerRole::Borrower) => self.fg,
                    (Theme::Bbs, PlayerRole::Trader) => self.up,
                    (Theme::Cga, PlayerRole::Trader) => self.dim,
                    (_, PlayerRole::Borrower) => self.logo,
                    (_, PlayerRole::Dealer) => self.neton,
                    (_, PlayerRole::Lender) => self.net,
                    (_, PlayerRole::Trader) => self.hd,
                },
                self.bg,
            ),
            Title => (self.ttf, self.ttb),
            Selected => (self.bg, self.fg),
            Logo => (self.logo, self.bg),
            Ghost => (self.gh, self.bg),
            Heading => (self.hd, self.bg),
            Body => (self.fg, self.bg),
            Dim => (self.dim, self.bg),
            Up => (self.up, self.bg),
            Down => (self.dn, self.bg),
            Line => (self.liq, self.bg),
            Net => (self.net, self.bg),
            Bright => (self.neton, self.bg),
            Alert => (self.bad, self.bg),
            Win => (self.okc, self.bg),
        };
        (color(fg, indexed), color(bg, indexed))
    }
}

fn color(hex: u32, indexed: bool) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    if !indexed {
        return Color::Rgb { r, g, b };
    }
    // Older terminals have a 6x6x6 color cube and a separate gray ramp.
    if r.abs_diff(g) < 12 && g.abs_diff(b) < 12 {
        return Color::AnsiValue(232 + (g.saturating_sub(3) / 10).min(23));
    }
    let component = |n: u8| {
        if n < 48 {
            0
        } else {
            1 + n.saturating_sub(75) / 40
        }
    };
    Color::AnsiValue(16 + 36 * component(r) + 6 * component(g) + component(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_keep_legible_existing_accents_in_every_theme() {
        use PlayerRole::*;
        for theme in [
            Theme::Amber,
            Theme::Bbs,
            Theme::Cga,
            Theme::Teletype,
            Theme::Phosphor,
        ] {
            let p = theme.palette();
            let mut used = Vec::new();
            for role in [Borrower, Dealer, Lender, Trader] {
                for indexed in [true, false] {
                    let (ink, paper) = p.colors(Ink::Player(role), indexed);
                    assert_ne!(ink, paper, "{theme:?} {role:?}");
                    if !indexed && !used.contains(&ink) {
                        used.push(ink);
                    }
                }
            }
            assert_eq!(
                used.len(),
                if theme == Theme::Teletype { 3 } else { 4 },
                "{theme:?}"
            );
        }
    }

    #[test]
    fn match_the_reference_palettes() {
        let html = include_str!("../docs/reference/floor-arcade-mock.html");
        let mut theme = Theme::Amber;
        for class in ["amber", "bbs", "cga", "paper", "phosphor"] {
            let rule = html
                .lines()
                .find(|line| line.starts_with(&format!(".t-{class}{{")))
                .unwrap();
            let p = theme.palette();
            for (key, value) in [
                ("bg", p.bg),
                ("fg", p.fg),
                ("dim", p.dim),
                ("hd", p.hd),
                ("ttb", p.ttb),
                ("ttf", p.ttf),
                ("logo", p.logo),
                ("gh", p.gh),
                ("up", p.up),
                ("dn", p.dn),
                ("liq", p.liq),
                ("net", p.net),
                ("neton", p.neton),
                ("bad", p.bad),
                ("okc", p.okc),
            ] {
                assert!(
                    rule.contains(&format!("--{key}:#{value:06x}")),
                    "{class} {key}"
                );
            }
            for ink in [Ink::Selected, Ink::Title, Ink::Body, Ink::Dim, Ink::Heading] {
                let (fg, bg) = p.colors(ink, true);
                assert_ne!(fg, bg);
            }
            theme = theme.next();
        }
        assert_eq!(theme, Theme::Amber);
    }
}

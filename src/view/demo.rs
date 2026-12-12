//! A single pass through the unedited practice wick. The terminal drives the
//! clock, so the example can never submit an action, play a cue or change a save.
use super::{Ink::*, Sheet, plot::Diagram};
use floor_engine::{Level, Puzzle};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Demo {
    Open,
    Dip,
    Sold,
    Low,
    Rising,
    Crossing,
    Rebound,
    #[default]
    Close,
}

impl Demo {
    /// Absolute offsets let a slow terminal skip frames without making the
    /// player wait. None leaves the finished diagram on screen without a timer.
    pub fn at(elapsed: Duration) -> (Self, Option<Duration>) {
        use Demo::*;
        [
            (Open, 650),
            (Dip, 840),
            (Sold, 1260),
            (Low, 1970),
            (Rising, 2160),
            (Crossing, 2340),
            (Rebound, 2520),
        ]
        .into_iter()
        .map(|(frame, ms)| (frame, Duration::from_millis(ms)))
        .find(|&(_, end)| elapsed < end)
        .map_or((Close, None), |(frame, end)| (frame, Some(end)))
    }
}

impl Sheet {
    pub(super) fn practice_demo(&mut self, step: Demo) {
        let Puzzle::Path(tape) = Level::Practice.board(0).puzzle else {
            unreachable!()
        };
        let replay = tape.play(0, &[]).expect("practice starts with one loan");
        let sale = replay
            .sale
            .expect("the unedited practice week must show a sale");
        let day = replay.candles[sale];
        let tokens = replay.loan.tokens;
        self.split(
            (Selected, " FIRST STEPS ".into()),
            (Net, "PRACTICE   /   1 SWAP".into()),
        );
        self.space_at(13);
        self.line(
            Heading,
            "Swap two days to keep every low above the sale line.",
        );
        self.pad_to(if self.height == 14 { 4 } else { 3 });

        // Separate the two crossings even on the shortest screen. The X stays
        // put on the way back up because the margin sale is irreversible.
        let w = self.width;
        let mut path = Diagram::new(w, 8);
        let (fall, rise) = (18, w - 21);
        let low = (fall + rise) / 2;
        path.label(
            0,
            0,
            Net,
            &format!("DAY {}   /   BEFORE YOUR SWAP", sale + 1),
        );
        path.label(0, 2, Heading, &format!("${} OPEN", day.open));
        path.label(10, 2, Up, &"─".repeat(fall - 10));
        path.label(
            0,
            4,
            Line,
            &format!(
                "{} {} SALE LINE",
                day.line,
                "┄".repeat(w - day.line.to_string().len() - 11)
            ),
        );
        path.dot(fall, 2, Bright, if step == Demo::Open { '◆' } else { '┐' });
        if step >= Demo::Dip {
            path.dot(fall, 3, Bright, '│');
        }
        if step >= Demo::Sold {
            path.dot(fall, 4, Selected, 'X');
        }
        if step >= Demo::Low {
            path.dot(fall, 5, Bright, '│');
            path.label(
                fall,
                6,
                Bright,
                &format!("└{}▼", "─".repeat(low - fall - 1)),
            );
            path.label(low - 4, 7, Bright, &format!("LOW ${}", day.low));
        }
        if step >= Demo::Rising {
            path.label(low + 1, 6, Up, &format!("{}┘", "─".repeat(rise - low - 1)));
            path.dot(rise, 5, Up, '│');
        }
        if step >= Demo::Crossing {
            path.dot(rise, 4, Up, '┼');
        }
        if step >= Demo::Rebound {
            for y in 1..=3 {
                path.dot(rise, y, Up, '│');
            }
        }
        if step == Demo::Close {
            path.label(rise, 0, Up, "┌───────◆");
            path.label(w - 10, 0, Bright, &format!("CLOSE ${}", day.close));
        }
        self.rows.extend(path.rows());
        self.space_at(14);
        let holds = format!("HOLDS {tokens} TOKENS");
        let margin = if step >= Demo::Sold {
            (Alert, format!("SOLD AT {}", day.line))
        } else {
            (Heading, holds.clone())
        };
        self.rows.push(vec![
            (Net, "MARGIN  ".into()),
            margin,
            (Dim, format!("{}│   ", " ".repeat(low - 23))),
            (Net, "FLOOR  ".into()),
            (Win, holds),
        ]);
    }
}

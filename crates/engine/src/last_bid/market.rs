//! Reproducible fictional markets. Quotes below are whole-lot prices at
//! a $120 reference. A move in settlement shifts every leg together.
//! Neither the target nor the winning bid enters the quote calculation.
use super::{Exit, LOT, Money, Shift, Tape};
use crate::usd;

struct Draw(u32);

impl Draw {
    fn below(&mut self, n: u32) -> i32 {
        self.0 = self.0.wrapping_add(0x9e3779b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        ((x ^ (x >> 16)) % n) as i32
    }
}

impl Tape {
    // Display floors at the reference so that exact settlement and
    // rivals remain private. Both bridge columns are for one lot.
    pub(super) fn forecast(&self) -> String {
        let move_by = (self.settlement - 120) * LOT;
        let floor = |exit| {
            let [drop, rise] = self.delivery(exit).map(|d| d.net());
            drop.min(rise) - Money::dollars(move_by)
        };
        let late = self.late();
        let spread = late.spread();
        format!(
            "Local 5/10 {}/{}  Bridge {}  Lock {}  C {} {}{}",
            usd(Money::dollars(self.local[0] - move_by)),
            usd(Money::dollars(self.local[1] - 2 * move_by)),
            usd(floor(Exit::Bridge)),
            usd(floor(Exit::Hedged)),
            usd(late.ask),
            if spread > Money::ZERO { "+" } else { "" },
            usd(spread)
        )
    }
}

pub(super) fn generate(shift: Shift, code: u16) -> (Tape, [&'static str; 2]) {
    let mut draw = Draw((u32::from(code) << 2) | shift.number() as u32);
    let regime = draw.below(100);
    let mut ranges = ["Busy   95-96%", "Quiet  91-94%"];
    let mut rivals = [95 + draw.below(2), 91 + draw.below(4)];
    let depth = draw.below(3);
    let basis = draw.below(3);
    let weak = 544 + draw.below(20);
    // Local depth, two gross delivery quotes, and a standing buyer for C.
    // The short gains $45 in a fall and loses $55 in a rally after fees.
    let (local, bridge, late_exit) = match regime {
        // Deep books or a split between the local pool and the bridge.
        0..=4 => {
            ranges[0] = "Busy   93-94%";
            rivals[0] = 93 + draw.below(2);
            (
                [598 + depth, 1192 + draw.below(3)],
                [540 + basis, 636 + basis],
                weak,
            )
        }
        5..=8 => (
            [603 + depth, 1204 + draw.below(2)],
            [540 + basis, 636 + basis],
            weak,
        ),
        9..=27 => {
            let delivery = if draw.below(2) == 0 {
                [603 + basis, 635 + basis]
            } else {
                [558 + basis, 658 + basis]
            };
            ([602 + depth, 1160 + draw.below(36)], delivery, weak)
        }
        // Both queues are competitive. In some markets the first queue
        // is already out of reach even at the highest legal bid.
        28..=59 => {
            // In an overlapping range, 97% secures the lot while a
            // cheaper bid can improve the duel score at the risk of a miss.
            if regime < 50 {
                ranges[1] = "Quiet  94-96%";
                rivals[1] = 94 + draw.below(3);
            } else {
                ranges[1] = "Quiet  95-96%";
                rivals[1] = 95 + draw.below(2);
            }
            if draw.below(6) == 0 {
                ranges[0] = "Busy   96-98%";
                rivals[0] = 96 + draw.below(3);
            }
            let local = [604 + depth, 1150 + draw.below(40)];
            match draw.below(4) {
                0 => (local, [589 + basis, 689 + basis], 569 + draw.below(14)),
                1 => (local, [634 + basis, 665 + basis], weak),
                // A short improves the bridge floor but ties up cash
                // through a second, profitable sale.
                2 => (local, [568 + basis, 668 + basis], 594 + draw.below(4)),
                _ => (
                    [575 + depth, 1100 + draw.below(32)],
                    [604 + basis, 668 + basis],
                    594 + draw.below(4),
                ),
            }
        }
        // Thin local book or a full first queue.
        60..=77 => {
            if draw.below(2) == 0 {
                (
                    [537 + draw.below(12), 1010 + draw.below(40)],
                    [578 + basis, 678 + basis],
                    weak,
                )
            } else {
                ranges[0] = "Busy   97-98%";
                rivals[0] = 97 + draw.below(2);
                (
                    [594 + depth, 1120 + draw.below(48)],
                    [557 + basis, 657 + basis],
                    592 + draw.below(5),
                )
            }
        }
        // Distressed early inventory and strong demand at the late auction.
        _ => {
            if draw.below(3) == 0 {
                // A losing promise still costs a fee. Even a single fee
                // can consume the entire cushion on this late sale.
                ranges[1] = "Quiet  94-96%";
                rivals[1] = 94 + draw.below(3);
                (
                    [530 + depth, 1000 + draw.below(40)],
                    [490 + basis, 590 + basis],
                    match shift {
                        Shift::Crossing => 614,
                        _ => 599,
                    },
                )
            } else {
                ranges[0] = "Busy   93-94%";
                rivals[0] = 93 + draw.below(2);
                (
                    [531 + draw.below(16), 988 + draw.below(60)],
                    [480 + basis, 580 + basis],
                    615 + draw.below(7),
                )
            }
        }
    };
    if draw.below(2) == 1 {
        ranges.swap(0, 1);
        rivals.swap(0, 1);
    }
    let settlement = 120 + draw.below(4);
    // Shallow pools reduce proceeds per lot on both venues.
    let impact = match shift {
        Shift::Double => draw.below(4),
        Shift::Thin => 4 + draw.below(4),
        Shift::Crossing => 0,
    };
    let delta = LOT * (settlement - 120) - impact;
    (
        Tape {
            settlement,
            rivals,
            local: [local[0] + delta, local[1] + 2 * delta],
            bridge: bridge.map(|price| price + delta),
            short_close: [settlement - 10, settlement + 10],
            late_exit,
        },
        ranges,
    )
}

//! Deterministic lending puzzles for Floor Arcade.
//!
//! A client selects a [Level] or supplies a UTC day to [daily]. It drives a
//! [Round] with zero-based [Action]s and renders its [Phase]. Time, sound,
//! storage and key bindings stay in the client. A round owns its board so a
//! retry uses exactly the same quotes, moves and closing print.
//!
//! ## Locking a quote and drafting a move
//!
//! ```
//! use floor_engine::{Action, Level, Phase, Round};
//!
//! let mut round = Round::new(Level::Squeeze.board(42));
//! assert!(matches!(round.phase, Phase::Choose(_)));
//! round.act(Action::Confirm); // Lock the quote before showing prices.
//! round.act(Action::Pick(0));
//! round.act(Action::Pick(1));
//! assert!(matches!(&round.phase, Phase::Arrange(p) if p.swaps.len() == 1));
//! assert_eq!(round.attempts, 0);
//! round.act(Action::Undo);
//! assert_eq!(round.score(), None);
//! ```
//!
//! [last_bid] drives a separate buyer game, with a fixed routing exercise
//! and synthetic scored shifts. [Money] carries
//! micro-USDC through loan comparisons, the [auction] waterfall and scoring.
//! The client can show rounded cents without changing a winning decision.
pub mod auction;
mod campaign;
mod desk;
mod hints;
pub mod last_bid;
mod loan;
mod round;
mod tape;

pub use campaign::*;
pub use desk::*;
pub use loan::*;
pub use round::*;
pub use tape::*;

/// Learning the controls is free. Hints and retries affect only the last star.
pub fn stars(efficient: bool, attempts: u16, hints: usize) -> u8 {
    if !efficient {
        1
    } else if attempts == 1 && hints <= 1 {
        3
    } else {
        2
    }
}

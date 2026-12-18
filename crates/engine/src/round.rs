use crate::{Board, Efficiency, Level, Puzzle, Replay, Report, Swap, stars};

#[derive(Debug)]
pub struct Plan {
    pub offer: usize,
    pub swaps: Vec<Swap>,
    pub first: Option<usize>,
}

impl Plan {
    fn new(offer: usize) -> Self {
        Self {
            offer,
            swaps: vec![],
            first: None,
        }
    }
}

#[derive(Debug)]
pub enum Receipt {
    Path {
        replay: Replay,
        swaps: usize,
        best: Efficiency,
    },
    Decision(Report),
}

impl Receipt {
    pub fn miss(&self) -> Option<&str> {
        match self {
            Self::Path { replay, .. } => replay.miss.as_deref(),
            Self::Decision(report) => report.miss.as_deref(),
        }
    }

    pub fn efficient(&self) -> bool {
        match self {
            Self::Path {
                replay,
                swaps,
                best,
            } => replay.scoring_cost == best.cost && swaps == &best.swaps,
            Self::Decision(report) => report.efficient,
        }
    }
}

#[derive(Debug)]
/// A quote becomes binding when [Action::Confirm] leaves [Phase::Choose].
/// Single-offer puzzles begin at [Phase::Arrange]. A desk decision goes
/// straight from [Phase::Choose] to [Phase::Result].
pub enum Phase {
    Choose(usize),
    Arrange(Plan),
    Result(Receipt),
}

#[derive(Debug)]
pub struct Round {
    pub board: Board,
    pub phase: Phase,
    pub attempts: u16,
    pub hints: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Client-independent inputs. Picks refer to the current display order.
pub enum Action {
    /// Zero-based offer, desk choice or day, depending on [Phase].
    Pick(usize),
    Cycle,
    Previous,
    Confirm,
    Undo,
    Hint,
    Retry,
}

impl Round {
    pub fn new(board: Board) -> Self {
        let phase = match &board.puzzle {
            Puzzle::Path(tape) if tape.loans.len() == 1 => Phase::Arrange(Plan::new(0)),
            Puzzle::Path(_) | Puzzle::Decision(_) => Phase::Choose(0),
        };
        Self {
            board,
            phase,
            attempts: 0,
            hints: 0,
        }
    }

    /// A solved practice returns zero stars. A miss or an unfinished plan
    /// returns `None` so clients can distinguish both from success.
    pub fn score(&self) -> Option<u8> {
        match &self.phase {
            Phase::Result(receipt) if receipt.miss().is_none() => {
                Some(if self.board.level == Level::Practice {
                    0
                } else {
                    stars(receipt.efficient(), self.attempts, self.hints)
                })
            }
            _ => None,
        }
    }

    fn retry(&mut self) {
        let fresh = Self::new(self.board.clone());
        if self.score().is_some() {
            *self = fresh;
        } else {
            self.phase = fresh.phase;
        }
    }

    /// Apply one input. A complete pair stages a swap without consuming an
    /// attempt. Confirmation requires at least one pair and no half-picked day.
    /// After a miss, the first number is also the first pick of the next try.
    pub fn act(&mut self, action: Action) {
        use Action::*;
        if action == Hint && self.score().is_none() {
            self.hints = (self.hints + 1).min(self.board.hints.len());
            return;
        }
        if matches!(self.phase, Phase::Result(_))
            && self.score().is_none()
            && matches!(action, Pick(_) | Cycle | Previous | Confirm)
        {
            self.retry();
            if action == Confirm {
                return;
            }
        }
        match action {
            Retry
                if matches!(self.phase, Phase::Arrange(_))
                    && matches!(&self.board.puzzle,Puzzle::Path(t) if t.loans.len()>1) =>
            {
                // Seeing the path, then reopening offers, is no longer a blind first attempt.
                self.attempts = self.attempts.saturating_add(1);
                self.retry();
            }
            Retry => self.retry(),
            Pick(_) | Cycle | Previous => match &mut self.phase {
                Phase::Choose(selected) => {
                    let count = match &self.board.puzzle {
                        Puzzle::Path(tape) => tape.loans.len(),
                        Puzzle::Decision(desk) => desk.choices().len(),
                    };
                    match action {
                        Pick(i) if i < count => *selected = i,
                        Cycle => *selected = (*selected + 1) % count,
                        Previous => *selected = (*selected + count - 1) % count,
                        _ => {}
                    }
                }
                Phase::Arrange(plan) => {
                    let (Pick(i), Puzzle::Path(tape)) = (action, &self.board.puzzle) else {
                        return;
                    };
                    if i >= tape.cards.len() || plan.swaps.len() >= tape.max_swaps {
                        return;
                    }
                    match plan.first.take() {
                        None => plan.first = Some(i),
                        Some(a) if a != i => plan.swaps.push(Swap { a, b: i }),
                        Some(_) => {}
                    }
                }
                Phase::Result(_) => {}
            },
            Undo => {
                if let Phase::Arrange(plan) = &mut self.phase
                    && plan.first.take().is_none()
                {
                    plan.swaps.pop();
                }
            }
            Confirm => self.confirm(),
            Hint => {}
        }
    }

    fn confirm(&mut self) {
        let receipt = match (&self.phase, &self.board.puzzle) {
            (Phase::Choose(offer), Puzzle::Path(_)) => {
                self.phase = Phase::Arrange(Plan::new(*offer));
                return;
            }
            (Phase::Choose(index), Puzzle::Decision(desk)) => {
                Receipt::Decision(desk.play(*index).expect("choice comes from this desk"))
            }
            (Phase::Arrange(plan), Puzzle::Path(tape))
                if plan.first.is_none() && !plan.swaps.is_empty() =>
            {
                Receipt::Path {
                    replay: tape
                        .play(plan.offer, &plan.swaps)
                        .expect("validated day pair"),
                    swaps: plan.swaps.len(),
                    best: tape.best().expect("every published board has a solution"),
                }
            }
            (Phase::Result(_), _) | (Phase::Arrange(_), _) => return,
        };
        self.attempts = self.attempts.saturating_add(1);
        self.phase = Phase::Result(receipt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    #[test]
    fn lock_then_stage_and_undo_before_replay() {
        let mut r = Round::new(Level::Squeeze.board(0));
        for action in [Cycle, Confirm, Pick(2), Pick(6), Pick(0), Pick(1), Undo] {
            r.act(action);
        }
        assert!(matches!(&r.phase,Phase::Arrange(p) if p.offer==1 && p.swaps.len()==1));
        assert_eq!(r.attempts, 0);
        r.act(Confirm);
        assert!(r.score().is_some());
    }

    #[test]
    fn numbers_retry_without_losing_the_first_key() {
        let mut r = Round::new(Level::Bounce.board(0));
        for action in [Pick(0), Pick(1), Confirm, Pick(0), Pick(4), Confirm] {
            r.act(action);
        }
        assert_eq!(r.score(), Some(2));
        r.act(Retry);
        for action in [Pick(0), Pick(4), Confirm] {
            r.act(action);
        }
        assert_eq!(r.score(), Some(3));
    }
}

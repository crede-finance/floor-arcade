use crate::{Board, Efficiency, Level, Puzzle, Replay, Report, Swap, Tape, stars};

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

    pub fn can_pick(&self, tape: &Tape) -> bool {
        self.swaps.len() < tape.max_swaps
    }

    pub fn can_undo(&self) -> bool {
        self.first.is_some() || !self.swaps.is_empty()
    }

    pub fn can_confirm(&self) -> bool {
        self.first.is_none() && !self.swaps.is_empty()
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
    pub step_hint: usize,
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

impl Phase {
    fn opening(puzzle: &Puzzle) -> Self {
        let choices = puzzle.available_choices();
        let first = *choices.first().expect("every board has a playable choice");
        if matches!(puzzle, Puzzle::Path(tape) if tape.loans.len() == 1) {
            Self::Arrange(Plan::new(first))
        } else {
            Self::Choose(first)
        }
    }

    fn select(&mut self, puzzle: &Puzzle, action: Action) -> bool {
        use Action::*;
        match self {
            Self::Choose(selected) => {
                let choices = puzzle.available_choices();
                match action {
                    Pick(i) if choices.contains(&i) => *selected = i,
                    Cycle | Previous if choices.len() > 1 => {
                        let step = if action == Cycle {
                            1
                        } else {
                            choices.len() - 1
                        };
                        let Some(i) = choices.iter().position(|i| i == selected) else {
                            return false;
                        };
                        *selected = choices[(i + step) % choices.len()];
                    }
                    _ => return false,
                }
            }
            Self::Arrange(plan) => {
                let (Pick(i), Puzzle::Path(tape)) = (action, puzzle) else {
                    return false;
                };
                if i >= tape.cards.len() || !plan.can_pick(tape) {
                    return false;
                }
                match plan.first.take() {
                    None => plan.first = Some(i),
                    Some(a) if a != i => plan.swaps.push(Swap { a, b: i }),
                    Some(_) => {}
                }
            }
            Self::Result(_) => return false,
        }
        true
    }
}

impl Round {
    pub fn new(board: Board) -> Self {
        Self {
            phase: Phase::opening(&board.puzzle),
            board,
            attempts: 0,
            hints: 0,
            step_hint: 0,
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

    /// Restarting after seeing a hidden path spends the same attempt as Retry.
    pub fn restart_attempts(&self) -> u16 {
        let revealed = matches!(self.phase, Phase::Arrange(_))
            && matches!(&self.board.puzzle, Puzzle::Path(t) if t.loans.len() > 1);
        self.attempts.saturating_add(u16::from(revealed))
    }

    /// Apply one input. A complete pair stages a swap without consuming an
    /// attempt. Confirmation requires at least one pair and no half-picked day.
    /// An unavailable action returns false and leaves even a miss receipt intact.
    pub fn act(&mut self, action: Action) -> bool {
        use Action::*;
        let missed = matches!(&self.phase, Phase::Result(r) if r.miss().is_some());
        match action {
            Hint if self.score().is_none() => {
                self.step_hint = (self.step_hint + 1).min(3);
                self.hints = self.hints.max(self.step_hint);
            }
            Hint => return false,
            Retry => {
                self.step_hint = 0;
                if let (Phase::Result(Receipt::Path { replay, .. }), Puzzle::Path(t)) =
                    (&self.phase, &self.board.puzzle)
                    && replay.sale.is_some()
                    && t.average(replay.loan).is_some()
                    && t.offer_miss(replay.loan).is_none()
                {
                    let offer = t.loans.iter().position(|&l| l == replay.loan).unwrap();
                    self.phase = Phase::Arrange(Plan::new(offer));
                    return true;
                }
                if self.score().is_some() {
                    self.attempts = 0;
                    self.hints = 0;
                } else {
                    self.attempts = self.restart_attempts();
                }
                self.phase = Phase::opening(&self.board.puzzle);
            }
            Pick(_) | Cycle | Previous | Confirm if missed => {
                // A valid first key can start the next try directly.
                let mut next = Phase::opening(&self.board.puzzle);
                if action != Confirm && !next.select(&self.board.puzzle, action) {
                    return false;
                }
                self.phase = next;
            }
            Pick(_) | Cycle | Previous => return self.phase.select(&self.board.puzzle, action),
            Undo => {
                let Phase::Arrange(plan) = &mut self.phase else {
                    return false;
                };
                if !plan.can_undo() {
                    return false;
                }
                if plan.first.take().is_none() {
                    plan.swaps.pop();
                }
            }
            Confirm => return self.confirm(),
        }
        true
    }

    fn confirm(&mut self) -> bool {
        if let Phase::Choose(index) = self.phase
            && !self.board.puzzle.available_choices().contains(&index)
        {
            return false;
        }
        let receipt = match (&self.phase, &self.board.puzzle) {
            (Phase::Choose(offer), Puzzle::Path(tape)) => {
                // Keep every funded quote inspectable. Only public, binding
                // targets can prevent a lock, never the hidden week or draw.
                if tape.offer_miss(tape.loans[*offer]).is_some() {
                    return false;
                }
                self.step_hint = 0;
                self.phase = Phase::Arrange(Plan::new(*offer));
                return true;
            }
            (Phase::Choose(index), Puzzle::Decision(desk)) => {
                Receipt::Decision(desk.play(*index).expect("choice comes from this desk"))
            }
            (Phase::Arrange(plan), Puzzle::Path(tape)) if plan.can_confirm() => Receipt::Path {
                replay: tape
                    .play(plan.offer, &plan.swaps)
                    .expect("validated day pair"),
                swaps: plan.swaps.len(),
                best: tape.best().expect("every published board has a solution"),
            },
            (Phase::Result(_), _) | (Phase::Arrange(_), _) => return false,
        };
        self.attempts = self.attempts.saturating_add(1);
        self.phase = Phase::Result(receipt);
        true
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

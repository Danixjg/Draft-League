//! The draft order and the state of one draft. Plain data, no hidden engine state:
//! the App applies and undoes actions to try what-ifs.

use core_model::{ActionKind, ChampionId, DraftAction, Side};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use ActionKind::{Ban, Pick};
use Side::{Blue, Red};

/// Pro draft: bans B R B R B R, picks B R R B B R, bans R B R B, picks R B B R.
const SEQUENCE: [(Side, ActionKind); 20] = [
    (Blue, Ban),
    (Red, Ban),
    (Blue, Ban),
    (Red, Ban),
    (Blue, Ban),
    (Red, Ban),
    (Blue, Pick),
    (Red, Pick),
    (Red, Pick),
    (Blue, Pick),
    (Blue, Pick),
    (Red, Pick),
    (Red, Ban),
    (Blue, Ban),
    (Red, Ban),
    (Blue, Ban),
    (Red, Pick),
    (Blue, Pick),
    (Blue, Pick),
    (Red, Pick),
];

/// Champion id of a skipped ban: a team ran out of time, or lost the ban to a penalty.
pub const NO_BAN: &str = "";

/// `true` for a ban turn that was used without banning a champion.
pub fn is_skipped_ban(a: &DraftAction) -> bool {
    a.kind == Ban && a.champion.0 == NO_BAN
}

/// Whose turn it is and what they do.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    /// Index of the action in the draft (0..=19).
    pub seq: u8,
    pub side: Side,
    pub kind: ActionKind,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DraftError {
    #[error("the draft is complete")]
    Complete,
    #[error("not this action's turn (expected {expected:?})")]
    WrongTurn { expected: Turn },
    #[error("{0} is already picked, banned or locked")]
    Unavailable(ChampionId),
    #[error("a pick needs a champion")]
    NoChampion,
}

/// The whole draft as plain data.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DraftState {
    pub our_side: Side,
    pub actions: Vec<DraftAction>,
    /// Champions nobody can pick: played earlier in the series (Fearless).
    pub locked: HashSet<ChampionId>,
}

impl DraftState {
    pub fn new(our_side: Side) -> Self {
        DraftState {
            our_side,
            actions: Vec::new(),
            locked: HashSet::new(),
        }
    }

    /// The next action, or `None` when all 20 are done.
    pub fn next_turn(&self) -> Option<Turn> {
        let n = self.actions.len();
        let (side, kind) = *SEQUENCE.get(n)?;
        let seq = u8::try_from(n).ok()?;
        Some(Turn { seq, side, kind })
    }

    /// Number of actions of this kind taken by `side` so far.
    pub fn count(&self, side: Side, kind: ActionKind) -> usize {
        self.actions
            .iter()
            .filter(|a| a.side == side && a.kind == kind)
            .count()
    }

    /// Picked, banned or locked. (A skipped ban takes nothing.)
    pub fn is_unavailable(&self, c: &ChampionId) -> bool {
        self.locked.contains(c)
            || self
                .actions
                .iter()
                .any(|a| &a.champion == c && !is_skipped_ban(a))
    }

    /// Champions picked by `side`, in order.
    pub fn picks(&self, side: Side) -> Vec<&ChampionId> {
        self.actions
            .iter()
            .filter(|a| a.side == side && a.kind == Pick)
            .map(|a| &a.champion)
            .collect()
    }

    /// Uses `side`'s ban turn without banning anyone. Recorded as a ban of [`NO_BAN`].
    pub fn skip_ban(&mut self, side: Side) -> Result<DraftAction, DraftError> {
        self.apply(side, Ban, ChampionId(NO_BAN.into()))
    }

    /// Records an action after checking turn order and availability. A ban of
    /// [`NO_BAN`] is a skipped ban; a pick must name a champion.
    pub fn apply(
        &mut self,
        side: Side,
        kind: ActionKind,
        champion: ChampionId,
    ) -> Result<DraftAction, DraftError> {
        let expected = self.next_turn().ok_or(DraftError::Complete)?;
        if (expected.side, expected.kind) != (side, kind) {
            return Err(DraftError::WrongTurn { expected });
        }
        if champion.0 == NO_BAN {
            if kind == Pick {
                return Err(DraftError::NoChampion);
            }
        } else if self.is_unavailable(&champion) {
            return Err(DraftError::Unavailable(champion));
        }
        let action = DraftAction {
            seq: expected.seq,
            side,
            kind,
            champion,
            team: None,
        };
        self.actions.push(action.clone());
        Ok(action)
    }

    /// Removes and returns the last action.
    pub fn undo(&mut self) -> Option<DraftAction> {
        self.actions.pop()
    }
}

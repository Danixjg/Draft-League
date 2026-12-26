//! The draft order and the state of one draft. Plain data, no hidden engine state:
//! the App applies and undoes actions to try what-ifs.

use core_model::{ActionKind, ChampionId, DraftAction, Side};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use ActionKind::{Ban, Pick};

/// The pro draft: `(does the team that drafts first act, what it does)`. Bans 1 2 1 2 1 2,
/// picks 1 2 2 1 1 2, bans 2 1 2 1, picks 2 1 1 2.
const SEQUENCE: [(bool, ActionKind); 20] = [
    (true, Ban),
    (false, Ban),
    (true, Ban),
    (false, Ban),
    (true, Ban),
    (false, Ban),
    (true, Pick),
    (false, Pick),
    (false, Pick),
    (true, Pick),
    (true, Pick),
    (false, Pick),
    (false, Ban),
    (true, Ban),
    (false, Ban),
    (true, Ban),
    (false, Pick),
    (true, Pick),
    (true, Pick),
    (false, Pick),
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

/// A champion a team banned in an earlier game of the series. Bans don't carry over, but
/// teams repeat them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct EarlierBan {
    pub champion: ChampionId,
    /// The side the team is on now.
    pub side: Side,
    /// 1-based number of the game it was banned in.
    pub game: u8,
    /// One of the team's last two bans of that game, after the first picks.
    pub late: bool,
}

/// The whole draft as plain data.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DraftState {
    pub our_side: Side,
    /// The side that drafts first. Until 2025 always blue; since then teams choose side
    /// and draft order separately ("First Selection").
    pub first: Side,
    pub actions: Vec<DraftAction>,
    /// Champions nobody can pick: played earlier in the series (Fearless).
    pub locked: HashSet<ChampionId>,
    /// What both teams banned earlier in the series, in game and draft order.
    pub earlier_bans: Vec<EarlierBan>,
}

impl DraftState {
    /// An empty draft with blue drafting first; [`Self::arrange`] changes that.
    pub fn new(our_side: Side) -> Self {
        DraftState {
            our_side,
            first: Side::Blue,
            actions: Vec::new(),
            locked: HashSet::new(),
            earlier_bans: Vec::new(),
        }
    }

    pub fn we_draft_first(&self) -> bool {
        self.first == self.our_side
    }

    /// Sets our side and whether we draft first. What was entered so far stays, in the
    /// same order: each action goes to the team whose turn it was.
    pub fn arrange(&mut self, our_side: Side, we_draft_first: bool) {
        if our_side != self.our_side {
            for ban in &mut self.earlier_bans {
                ban.side = ban.side.opponent();
            }
        }
        self.our_side = our_side;
        self.first = if we_draft_first {
            our_side
        } else {
            our_side.opponent()
        };
        for i in 0..self.actions.len() {
            if let Some(turn) = self.turn(i) {
                self.actions[i].side = turn.side;
            }
        }
    }

    /// The `n`th action (0-based) of the draft.
    fn turn(&self, n: usize) -> Option<Turn> {
        let (by_first, kind) = *SEQUENCE.get(n)?;
        let side = if by_first {
            self.first
        } else {
            self.first.opponent()
        };
        let seq = u8::try_from(n).ok()?;
        Some(Turn { seq, side, kind })
    }

    /// The next action, or `None` when all 20 are done.
    pub fn next_turn(&self) -> Option<Turn> {
        self.turn(self.actions.len())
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

/// The bans of `game`, a finished draft, as a later game of the series sees them. `now`
/// says where the team on a side has gone.
pub(crate) fn earlier_bans(
    game: u8,
    actions: &[DraftAction],
    now: impl Fn(Side) -> Side,
) -> Vec<EarlierBan> {
    let mut late = false;
    let mut out = Vec::new();
    for a in actions {
        late |= a.kind == Pick;
        if a.kind == Ban && !is_skipped_ban(a) {
            out.push(EarlierBan {
                champion: a.champion.clone(),
                side: now(a.side),
                game,
                late,
            });
        }
    }
    out
}

//! Champion select: bans B R B R B R, picks B R R B B R, bans R B R B, picks R B B R.

use crate::ids::{ChampionId, Side, TeamId};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ActionKind {
    Ban,
    Pick,
}

/// One ban or pick, in draft order (`seq` 0..=19).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DraftAction {
    pub seq: u8,
    pub side: Side,
    pub kind: ActionKind,
    pub champion: ChampionId,
    pub team: Option<TeamId>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Draft {
    pub actions: Vec<DraftAction>,
}

//! One game (map) and its outcome.

use crate::course::Course;
use crate::draft::Draft;
use crate::ids::{ChampionId, GameId, PlayerId, Role, SeriesId, Side, TeamId};
use serde::{Deserialize, Serialize};

/// Points at one game inside one feed session of a series.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameRef {
    pub series_id: SeriesId,
    pub game_id: GameId,
    pub game_number: u8,
    /// 1 normally; 2 for the second feed session in the few files that have two.
    pub session: u8,
    /// GRID's `valid` flag at the end of the session. Skip invalid ones in stats and training.
    pub valid: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Participant {
    pub player: PlayerId,
    /// In-game nickname as GRID records it.
    pub name: String,
    pub team: TeamId,
    pub side: Side,
    pub champion: ChampionId,
    /// Inferred (GRID's `roles` is always empty).
    pub role: Option<Role>,
}

/// What teams race for early in a game.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ObjectiveKind {
    FirstBlood,
    VoidGrubs,
    Dragon,
    RiftHerald,
    Tower,
    Baron,
}

/// The first time a [`kind`](Self::kind) was taken in a game, and by whom.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FirstObjective {
    pub kind: ObjectiveKind,
    /// Game time in seconds, without pauses.
    pub t: u32,
    pub side: Side,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameRecord {
    pub game: GameRef,
    /// The league and split, as GRID names it ("LCS - Split 3 2026").
    pub event: String,
    /// `YYYY-MM-DD`, from the series' scheduled start. See [`crate::day`].
    pub date: String,
    pub patch: Option<String>,
    /// `(team, name as broadcast, side)` for both teams.
    pub teams: [(TeamId, String, Side); 2],
    pub draft: Draft,
    pub participants: Vec<Participant>,
    pub winner: Option<Side>,
    /// The first of each kind taken in the game, in [`ObjectiveKind`] order.
    pub firsts: Vec<FirstObjective>,
    /// How it went after the draft.
    pub course: Course,
}

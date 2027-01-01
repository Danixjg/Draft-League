//! One saved scrim (specs/14-scrims.md, "How a game is kept"): its data, its text and its
//! checks. A file holds only what the team entered, never match data. No I/O: the App
//! reads and writes the files.

use core_model::{day, ActionKind, ChampionId, Role, Side};
use draft_engine::{DraftError, DraftState, NO_BAN, ROLES};
use serde::{Deserialize, Serialize};

/// The highest format of the text this app reads. A higher number was written by a newer
/// version of the app.
pub const FORMAT: u32 = 2;
/// What every scrim file's name ends with: git and the check scripts keep these out.
pub const EXTENSION: &str = ".scrim.json";

/// One game of a scrim block, as the team entered it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Scrim {
    pub format: u32,
    /// `<block>-<game>`, so that saving a game twice can't make two games.
    pub id: String,
    /// The games drafted in one go.
    pub block: String,
    /// From 1.
    pub game: u8,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub patch: Option<String>,
    pub us: String,
    pub them: String,
    pub our_side: Side,
    /// Every ban and pick in order; the team of the first one drafted first.
    pub draft: Vec<Taken>,
    /// Who played what, both teams.
    pub picks: Vec<Played>,
    /// `None` when the result wasn't entered.
    pub we_won: Option<bool>,
    /// `None` when it wasn't entered; then the file doesn't mention it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<DecidedBy>,
    pub note: String,
    /// Who entered the game, then every change.
    pub log: Vec<Entry>,
}

/// What decided a game, not who (specs/15-game-story.md).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum DecidedBy {
    Draft,
    EarlyGame,
    /// A team fight.
    Fight,
    /// One mistake.
    Mistake,
}

/// One ban or pick.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub side: Side,
    pub kind: ActionKind,
    /// `None`: the team used its ban without banning anyone.
    pub champion: Option<ChampionId>,
}

/// A picked champion, in the role it was played.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Played {
    pub side: Side,
    pub role: Role,
    pub champion: ChampionId,
    /// Asked for our team only.
    pub player: Option<String>,
}

/// Who entered or changed the game.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub by: String,
    /// UTC, like `2026-12-29T18:42:00.000Z`.
    pub at: String,
}

/// What is wrong with a game. The coach reads these, after the file's name.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScrimError {
    #[error("it was saved by a newer version of this app")]
    Newer,
    #[error("it can't be read ({0})")]
    Unreadable(String),
    #[error("the date must look like 2026-12-29")]
    Date,
    #[error("it doesn't say who the scrim was against")]
    NoOpponent,
    #[error("its draft breaks the rules: {0}")]
    Rules(#[from] DraftError),
    #[error("its draft isn't finished")]
    Unfinished,
    #[error("each team needs its five picks, one in each role")]
    Picks,
    #[error("it doesn't say who played {0:?}")]
    NoPlayer(Role),
    #[error("it doesn't say who entered it")]
    NoEntry,
}

/// The format number of a game's file. Only a file with the choice gets the higher one,
/// so that an older app calls it newer instead of losing the choice at the next
/// correction; a file without it reads as before.
pub fn format_of(decided_by: Option<DecidedBy>) -> u32 {
    match decided_by {
        Some(_) => 2,
        None => 1,
    }
}

/// The id of game `game` of `block`.
pub fn id(block: &str, game: u8) -> String {
    format!("{block}-{game}")
}

impl Scrim {
    /// The date comes first, so that a folder lists the games in order.
    pub fn file_name(&self) -> String {
        format!("{}-{}{EXTENSION}", self.date, self.id)
    }

    /// Where the game stands in the order they were played: the later one is greater. By
    /// date, then by when it was first entered, because the ids of blocks say nothing
    /// about time; games entered together by block and game.
    pub fn age(&self) -> (Option<i32>, &str, &str, u8) {
        let entered = self.log.first().map_or("", |e| e.at.as_str());
        (day(&self.date), entered, &self.block, self.game)
    }

    /// The draft, replayed turn by turn through the rules.
    pub fn state(&self) -> Result<DraftState, ScrimError> {
        let mut state = DraftState::new(self.our_side);
        if let Some(first) = self.draft.first() {
            state.arrange(self.our_side, first.side == self.our_side);
        }
        for turn in &self.draft {
            // The rules take no champion as a skipped ban, and refuse it for a pick.
            let champion = turn
                .champion
                .clone()
                .unwrap_or_else(|| ChampionId(NO_BAN.into()));
            state.apply(turn.side, turn.kind, champion)?;
        }
        Ok(state)
    }

    /// Whether the game is whole. Of several problems, the first is named.
    pub fn check(&self) -> Result<(), ScrimError> {
        if self.format > FORMAT {
            return Err(ScrimError::Newer);
        }
        if day(&self.date).is_none() {
            return Err(ScrimError::Date);
        }
        if self.them.trim().is_empty() {
            return Err(ScrimError::NoOpponent);
        }
        let state = self.state()?;
        if state.next_turn().is_some() {
            return Err(ScrimError::Unfinished);
        }
        self.check_picks(&state)?;
        self.check_players()?;
        if self.log.is_empty() || self.log.iter().any(|e| e.by.trim().is_empty()) {
            return Err(ScrimError::NoEntry);
        }
        Ok(())
    }

    /// Each team's picks are the champions it drafted, one in each role.
    fn check_picks(&self, state: &DraftState) -> Result<(), ScrimError> {
        for side in [Side::Blue, Side::Red] {
            let team: Vec<&Played> = self.picks.iter().filter(|p| p.side == side).collect();
            // Five entries with all five roles and all five champions: one each.
            let whole = team.len() == ROLES.len()
                && ROLES.iter().all(|r| team.iter().any(|p| p.role == *r))
                && state
                    .picks(side)
                    .iter()
                    .all(|c| team.iter().any(|p| p.champion == **c));
            if !whole {
                return Err(ScrimError::Picks);
            }
        }
        Ok(())
    }

    /// Our five each have a player's name.
    fn check_players(&self) -> Result<(), ScrimError> {
        for role in ROLES {
            let named = self
                .picks
                .iter()
                .filter(|p| p.side == self.our_side && p.role == role)
                .all(|p| p.player.as_deref().is_some_and(|n| !n.trim().is_empty()));
            if !named {
                return Err(ScrimError::NoPlayer(role));
            }
        }
        Ok(())
    }
}

/// The text of a game's file. A game that isn't whole is never written.
pub fn to_text(scrim: &Scrim) -> Result<String, ScrimError> {
    scrim.check()?;
    serde_json::to_string_pretty(scrim).map_err(unreadable)
}

/// The game in a file's text.
pub fn from_text(text: &str) -> Result<Scrim, ScrimError> {
    /// The format number alone: a newer file may hold anything else.
    #[derive(Deserialize)]
    struct Head {
        format: u32,
    }
    let head: Head = serde_json::from_str(text).map_err(unreadable)?;
    if head.format > FORMAT {
        return Err(ScrimError::Newer);
    }
    let scrim: Scrim = serde_json::from_str(text).map_err(unreadable)?;
    scrim.check()?;
    Ok(scrim)
}

fn unreadable(e: serde_json::Error) -> ScrimError {
    ScrimError::Unreadable(e.to_string())
}

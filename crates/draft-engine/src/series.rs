//! A best-of series of drafts under Fearless rules (specs/03-draft.md, "Series and
//! Fearless"): a champion picked in an earlier game can't be picked again by either
//! team; bans don't carry over. Every pro event of 2025–26 plays this way. Plain data
//! like [`DraftState`]: the App keeps one and asks it for each next game's start.

use crate::state::{earlier_bans, DraftState};
use core_model::{ActionKind, ChampionId, DraftAction, Side};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SeriesError {
    #[error("a series is best of 1, 3 or 5, not {0}")]
    BestOf(u8),
    #[error("the draft isn't complete yet")]
    DraftIncomplete,
    #[error("the series is over")]
    Over,
}

/// One finished game of the series.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SeriesGame {
    pub our_side: Side,
    pub actions: Vec<DraftAction>,
    /// `Some(true)` if we won; `None` when the result wasn't entered.
    pub we_won: Option<bool>,
}

/// A champion played earlier in the series.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct UsedChampion {
    pub champion: ChampionId,
    /// 1-based game number.
    pub game: u8,
    /// Picked by our team (else by the opponent).
    pub ours: bool,
}

/// Fields are private so every `Series`, built or deserialised, has a valid
/// `best_of` ([`Series::new`]) and no game stored after it was over. Stored
/// drafts themselves aren't re-checked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(try_from = "SeriesData")]
pub struct Series {
    best_of: u8,
    games: Vec<SeriesGame>,
    /// A scrim block: wins don't end it, only the last game does.
    every_game: bool,
}

/// `Series` as stored, before validation.
#[derive(Deserialize)]
struct SeriesData {
    best_of: u8,
    games: Vec<SeriesGame>,
    /// Series saved before scrims existed don't say.
    #[serde(default)]
    every_game: bool,
}

impl TryFrom<SeriesData> for Series {
    type Error = SeriesError;

    fn try_from(d: SeriesData) -> Result<Self, SeriesError> {
        let mut s = Series::new(d.best_of)?;
        // Before the games go in: it decides which of them come too late.
        s.every_game = d.every_game;
        for game in d.games {
            if s.is_over() {
                return Err(SeriesError::Over);
            }
            s.games.push(game);
        }
        Ok(s)
    }
}

impl Series {
    pub fn new(best_of: u8) -> Result<Self, SeriesError> {
        if !matches!(best_of, 1 | 3 | 5) {
            return Err(SeriesError::BestOf(best_of));
        }
        Ok(Self {
            best_of,
            games: Vec::new(),
            every_game: false,
        })
    }

    /// Practice games: all `games` (1, 3 or 5) are played, whoever wins them.
    pub fn scrim(games: u8) -> Result<Self, SeriesError> {
        Ok(Self {
            every_game: true,
            ..Self::new(games)?
        })
    }

    /// Whether this is a scrim, which goes on after a team has won the majority.
    pub fn every_game(&self) -> bool {
        self.every_game
    }

    /// 1, 3 or 5.
    pub fn best_of(&self) -> u8 {
        self.best_of
    }

    /// The finished games, in order.
    pub fn games(&self) -> &[SeriesGame] {
        &self.games
    }

    /// 1-based number of the game being drafted next.
    pub fn game_number(&self) -> u8 {
        u8::try_from(self.games.len() + 1).unwrap_or(u8::MAX)
    }

    /// `(our wins, their wins)` over the games with a result.
    pub fn score(&self) -> (u8, u8) {
        let count = |won: bool| {
            let n = self.games.iter().filter(|g| g.we_won == Some(won)).count();
            u8::try_from(n).unwrap_or(u8::MAX)
        };
        (count(true), count(false))
    }

    /// Every game has been played, or, outside a scrim, a team has won the majority.
    pub fn is_over(&self) -> bool {
        let needed = self.best_of / 2 + 1;
        let (us, them) = self.score();
        let won = !self.every_game && (us >= needed || them >= needed);
        won || self.games.len() >= usize::from(self.best_of)
    }

    /// Whether we choose a side or the draft order for the next game: the loser of the
    /// last one does (LCS and LEC 2026), and the other team gets what is left. `None` for
    /// game 1, which each league decides its own way, and after a game without a result.
    pub fn we_choose(&self) -> Option<bool> {
        self.games.last()?.we_won.map(|won| !won)
    }

    /// Every champion picked in an earlier game, in game and draft order.
    pub fn used(&self) -> Vec<UsedChampion> {
        self.games
            .iter()
            .zip(1u8..)
            .flat_map(|(g, game)| {
                g.actions
                    .iter()
                    .filter(|a| a.kind == ActionKind::Pick)
                    .map(move |a| UsedChampion {
                        champion: a.champion.clone(),
                        game,
                        ours: a.side == g.our_side,
                    })
            })
            .collect()
    }

    /// Champions nobody may pick in the next game.
    pub fn locked(&self) -> HashSet<ChampionId> {
        self.used().into_iter().map(|u| u.champion).collect()
    }

    /// The empty draft of the next game, with what earlier games left behind and blue
    /// drafting first.
    pub fn next_game(&self, our_side: Side) -> DraftState {
        let mut s = DraftState::new(our_side);
        s.locked = self.locked();
        for (g, number) in self.games.iter().zip(1u8..) {
            let now = |side| {
                if side == g.our_side {
                    our_side
                } else {
                    our_side.opponent()
                }
            };
            s.earlier_bans.extend(earlier_bans(number, &g.actions, now));
        }
        s
    }

    /// Record a finished draft as the next game of the series.
    pub fn finish_game(
        &mut self,
        draft: &DraftState,
        we_won: Option<bool>,
    ) -> Result<(), SeriesError> {
        if self.is_over() {
            return Err(SeriesError::Over);
        }
        if draft.next_turn().is_some() {
            return Err(SeriesError::DraftIncomplete);
        }
        self.games.push(SeriesGame {
            our_side: draft.our_side,
            actions: draft.actions.clone(),
            we_won,
        });
        Ok(())
    }

    /// Take back the last finished game: its draft, as it was (with the locks it
    /// was drafted under), or `None` if no game has been finished.
    pub fn reopen_last_game(&mut self) -> Option<DraftState> {
        let last = self.games.pop()?;
        let mut s = self.next_game(last.our_side);
        // The first action is always the first team's.
        let first = last.actions.first().map_or(Side::Blue, |a| a.side);
        s.arrange(last.our_side, first == last.our_side);
        s.actions = last.actions;
        Some(s)
    }
}

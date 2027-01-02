//! The games as they were read from the match data, and what had to be left out of them.

use crate::scout::{GamesState, GamesStatus};
use core_model::GameRecord;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct MatchData {
    pub games: Vec<GameRecord>,
    /// Champions that the bundled list doesn't have, as the match data spells them, with
    /// the number of games each was in.
    pub unknown_champions: BTreeMap<String, u32>,
}

impl MatchData {
    /// What the screens say about these games. `unreadable` tells, for each series that
    /// couldn't be read, why.
    pub fn status(&self, unreadable: &[String]) -> GamesStatus {
        let series = unreadable.first().map(|first| {
            let count = unreadable.len();
            format!("{count} series could not be read (first: {first}).")
        });
        let gaps: Vec<String> = series.into_iter().chain(self.unknown()).collect();
        GamesStatus {
            state: GamesState::Ready,
            games: u32::try_from(self.games.len()).unwrap_or(u32::MAX),
            message: (!gaps.is_empty()).then(|| gaps.join(" ")),
        }
    }

    fn unknown(&self) -> Option<String> {
        let mut unknown: Vec<_> = self.unknown_champions.iter().collect();
        unknown.sort_by_key(|(_, games)| Reverse(**games));
        let named: Vec<String> = unknown
            .iter()
            .map(|(name, games)| match games {
                1 => format!("{name} (1 game)"),
                _ => format!("{name} ({games} games)"),
            })
            .collect();
        let (last, others) = named.split_last()?;
        let (what, whose, list) = if others.is_empty() {
            ("a champion", "Its", last.clone())
        } else {
            let list = format!("{} and {last}", others.join(", "));
            ("champions", "Their", list)
        };
        Some(format!(
            "The match data has {what} this app doesn't know: {list}. {whose} picks and bans \
             are left out. The app needs a newer champion list."
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::game;
    use core_model::Side;

    fn with_unknown(champions: &[(&str, u32)]) -> MatchData {
        let named = champions.iter().map(|(name, n)| (name.to_string(), *n));
        MatchData {
            games: vec![game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue)],
            unknown_champions: named.collect(),
        }
    }

    #[test]
    fn games_without_a_gap_need_no_message() {
        let status = with_unknown(&[]).status(&[]);
        assert_eq!((status.state, status.games), (GamesState::Ready, 1));
        assert_eq!(status.message, None);
    }

    #[test]
    fn unknown_champions_are_named_with_their_games_and_what_to_do() {
        let message = |champions: &[(&str, u32)]| with_unknown(champions).status(&[]).message;
        assert_eq!(
            message(&[("Newchamp", 1)]).as_deref(),
            Some(
                "The match data has a champion this app doesn't know: Newchamp (1 game). \
                 Its picks and bans are left out. The app needs a newer champion list."
            )
        );
        // The one in most games first.
        assert_eq!(
            message(&[("Anew", 2), ("Bnew", 12), ("Cnew", 2)]).as_deref(),
            Some(
                "The match data has champions this app doesn't know: Bnew (12 games), \
                 Anew (2 games) and Cnew (2 games). Their picks and bans are left out. \
                 The app needs a newer champion list."
            )
        );
    }

    #[test]
    fn unreadable_series_are_counted_beside_unknown_champions() {
        let unreadable = ["s8: broken".to_string(), "s9: cut off".to_string()];
        let message = with_unknown(&[]).status(&unreadable).message;
        let series = "2 series could not be read (first: s8: broken).";
        assert_eq!(message.as_deref(), Some(series));
        let both = with_unknown(&[("Newchamp", 3)]).status(&unreadable).message;
        let both = both.unwrap();
        assert!(both.starts_with(&format!("{series} The match data has")));
        assert!(both.contains("Newchamp (3 games)"));
    }
}

//! The opponent on the Draft screen (specs/10-opponent-draft.md): who they are, each
//! player's champions, and what is left of them in this draft.

use crate::draft_view::name_of;
use crate::engines::draft::{DraftState, OpponentProfile, PlayerPool, Series};
use crate::games::{GamesState, GamesStatus};
use crate::scout::ScoutGame;
use crate::vm::Role;
use champions::Champions;
use core_model::{ActionKind, ChampionId, DraftFormat, GameRecord, TeamId};
use serde::{Deserialize, Serialize};

/// Champions shown per player.
pub const SHOWN: usize = 6;

/// The chosen team. The name is kept so it still shows without the match data.
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct TeamRef {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct PoolChampionView {
    pub champion: String,
    pub name: String,
    pub picks: u32,
    pub wins: u32,
    pub known_results: u32,
    /// Why they can't pick it any more: "Banned", "Picked", "Locked, game 1".
    pub unavailable: Option<String>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct OpponentPlayerView {
    pub name: String,
    pub role: Option<Role>,
    /// Games the pool is counted from.
    pub games: u32,
    /// Their most-played champions, at most [`SHOWN`].
    pub champions: Vec<PoolChampionView>,
    /// Champions of the whole pool still available, out of `total`.
    pub left: u32,
    pub total: u32,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct OpponentView {
    pub team: TeamRef,
    /// The team's games in the match data, and the date of the latest.
    pub games: u32,
    pub latest: Option<String>,
    pub players: Vec<OpponentPlayerView>,
    /// Why there are no players.
    pub note: Option<String>,
}

/// A team found in the match data.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownTeam {
    pub profile: OpponentProfile,
    pub games: u32,
    pub latest: String,
}

/// `team`'s profile from the loaded games, which are in playing order.
pub fn find_team(games: &[ScoutGame], team: &str) -> Option<KnownTeam> {
    let id = TeamId(team.into());
    let records: Vec<&GameRecord> = games.iter().map(|g| &g.record).collect();
    let profile = OpponentProfile::build(&records, &id)?;
    let theirs: Vec<&ScoutGame> = games
        .iter()
        .filter(|g| g.record.game.valid && g.record.teams.iter().any(|(t, _, _)| t == &id))
        .collect();
    Some(KnownTeam {
        profile,
        games: u32::try_from(theirs.len()).unwrap_or(u32::MAX),
        latest: theirs.last().map(|g| g.date.clone())?,
    })
}

/// The panel for `team`, against the draft on screen.
pub fn opponent_view(
    team: &TeamRef,
    known: Option<&KnownTeam>,
    status: &GamesStatus,
    state: &DraftState,
    series: Option<&Series>,
    champions: &Champions,
) -> OpponentView {
    let note = if state.format != DraftFormat::Tournament {
        Some("Opponents are used in the Tournament format.")
    } else if known.is_some() {
        None
    } else {
        Some(match status.state {
            GamesState::NoData => "Opponents need the match data (see Settings).",
            GamesState::Loading => "Match data is still loading…",
            GamesState::Failed => "The match data could not be read (see Settings).",
            GamesState::Ready => "No games for this team.",
        })
    };
    let players = match known {
        Some(k) if note.is_none() => k
            .profile
            .lineup()
            .iter()
            .map(|p| player_view(p, state, series, champions))
            .collect(),
        _ => Vec::new(),
    };
    OpponentView {
        team: team.clone(),
        games: known.map_or(0, |k| k.games),
        latest: known.map(|k| k.latest.clone()),
        players,
        note: note.map(str::to_string),
    }
}

fn player_view(
    p: &PlayerPool,
    state: &DraftState,
    series: Option<&Series>,
    champions: &Champions,
) -> OpponentPlayerView {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let left = p
        .champions
        .iter()
        .filter(|e| !state.is_unavailable(&e.champion))
        .count();
    OpponentPlayerView {
        name: p.name.clone(),
        role: p.role,
        games: p.games,
        champions: p
            .champions
            .iter()
            .take(SHOWN)
            .map(|e| PoolChampionView {
                name: name_of(champions, &e.champion),
                champion: e.champion.0.clone(),
                picks: e.picks,
                wins: e.wins,
                known_results: e.known_results,
                unavailable: why_unavailable(&e.champion, state, series),
            })
            .collect(),
        left: count(left),
        total: count(p.champions.len()),
    }
}

fn why_unavailable(c: &ChampionId, state: &DraftState, series: Option<&Series>) -> Option<String> {
    if let Some(a) = state.actions.iter().find(|a| &a.champion == c) {
        return Some(match a.kind {
            ActionKind::Ban => "Banned".into(),
            ActionKind::Pick => "Picked".into(),
        });
    }
    state.locked.contains(c).then(|| {
        let game = series.and_then(|s| s.used().into_iter().find(|u| &u.champion == c));
        game.map_or_else(|| "Locked".into(), |u| format!("Locked, game {}", u.game))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::engines::draft::Fearless;
    use crate::scout::tests::game;
    use crate::vm::Side;

    /// RED's bot laner picks these, one per game; RED wins the first.
    fn games(picks: &[&str]) -> Vec<ScoutGame> {
        picks
            .iter()
            .zip(1u8..)
            .map(|(champ, n)| {
                let winner = if n == 1 { Side::Red } else { Side::Blue };
                let date = format!("2026-01-{n:02}");
                let mut g = game(n, "LCS", &date, "BLUE", "RED", winner);
                g.record.participants[1].role = Some(Role::Bot);
                g.record.participants[1].champion = ChampionId((*champ).into());
                g
            })
            .collect()
    }

    fn view(known: &KnownTeam, state: &DraftState, series: Option<&Series>) -> OpponentView {
        let team = TeamRef {
            id: "RED".into(),
            name: "Team RED".into(),
        };
        let status = GamesStatus {
            state: GamesState::Ready,
            games: 0,
            message: None,
        };
        let c = Champions::load_bundled().unwrap();
        opponent_view(&team, Some(known), &status, state, series, &c)
    }

    #[test]
    fn a_team_is_found_with_all_its_games_and_latest_date() {
        let mut games = games(&["Jinx", "Jinx", "Ezreal"]);
        games[2].record.game.valid = false;
        let k = find_team(&games, "RED").unwrap();
        assert_eq!((k.games, k.latest.as_str()), (2, "2026-01-02"));
        assert!(find_team(&games, "NOBODY").is_none());
    }

    #[test]
    fn champions_say_why_they_are_gone_and_the_count_covers_the_whole_pool() {
        let pool = [
            "Jinx", "Jinx", "Ezreal", "Kaisa", "Varus", "Ashe", "Draven", "Zeri",
        ];
        let known = find_team(&games(&pool), "RED").unwrap();

        // Game 1 of the series used Ezreal; game 2 bans Jinx and picks Varus.
        let mut series = Series::new(DraftFormat::Tournament, 3, Fearless::Hard).unwrap();
        let fill = |s: &mut DraftState, names: &[&str]| {
            for n in names {
                let t = s.next_turn().unwrap();
                s.apply(t.side, t.kind, ChampionId((*n).into())).unwrap();
            }
        };
        let mut one = series.next_game(Side::Blue);
        fill(
            &mut one,
            &[
                "Aatrox", "Ahri", "Akali", "Akshan", "Alistar", "Ambessa", "Ezreal", "Annie",
                "Amumu", "Anivia", "Azir", "Bard", "Braum", "Briar", "Brand", "Corki", "Darius",
                "Diana", "Ekko", "Elise",
            ],
        );
        series.finish_game(&one, None).unwrap();
        let mut two = series.next_game(Side::Blue);
        fill(
            &mut two,
            &[
                "Jinx", "Ahri", "Akali", "Akshan", "Alistar", "Ambessa", "Varus",
            ],
        );

        let v = view(&known, &two, Some(&series));
        let p = &v.players[0];
        assert_eq!((p.role, p.games), (Some(Role::Bot), 8));
        assert_eq!(p.champions.len(), SHOWN);
        let jinx = &p.champions[0];
        assert_eq!((jinx.name.as_str(), jinx.picks, jinx.wins), ("Jinx", 2, 1));
        let why = |id: &str| {
            let c = p.champions.iter().find(|c| c.champion == id).unwrap();
            c.unavailable.clone()
        };
        assert_eq!(why("Jinx").as_deref(), Some("Banned"));
        assert_eq!(why("Varus").as_deref(), Some("Picked"));
        assert_eq!(why("Ezreal").as_deref(), Some("Locked, game 1"));
        assert_eq!(why("Ashe"), None);
        assert_eq!((p.left, p.total), (4, 7));
        assert_eq!(v.note, None);
    }
}

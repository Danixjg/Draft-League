//! A team on the Draft screen (specs/10-opponent-draft.md), ours or theirs: who they are,
//! each player's champions, and what is left of them in this draft.

use crate::draft_view::name_of;
use crate::scout::{GamesState, GamesStatus};
use champions::Champions;
use core_model::{ActionKind, ChampionId, GameRecord, Role, Side, TeamId};
use draft_engine::{DraftState, NextGames, PlayerPool, Series, TeamProfile, METRIC_K};
use serde::{Deserialize, Serialize};

/// Champions shown per player.
pub const SHOWN: usize = 6;
/// Likely champions shown per player and game, as many as the tests count.
const LIKELY: usize = METRIC_K;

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
    /// Why they can't pick it any more: "Banned", "Picked", or the game of the series it
    /// is locked from, "Game 1".
    pub gone: Option<String>,
    /// The same as a sentence.
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct PlayerView {
    pub name: String,
    pub role: Option<Role>,
    /// Games the pool is counted from.
    pub games: u32,
    /// Their most-played champions, at most [`SHOWN`].
    pub champions: Vec<PoolChampionView>,
    /// Champions of the whole pool still available, out of `total`.
    pub left: u32,
    pub total: u32,
    /// What they are likely to pick in each game of the series after this one.
    pub next: Vec<NextGameView>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct NextGameView {
    pub game: u8,
    /// How many games are still to be played before it.
    pub before: u8,
    /// The most likely first.
    pub champions: Vec<NextPickView>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct NextPickView {
    pub champion: String,
    pub name: String,
    /// How likely it is, in percent of the first one.
    pub likely: u8,
    /// How often they picked it.
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct TeamView {
    pub team: TeamRef,
    /// The team's games in the match data, and the date of the latest.
    pub games: u32,
    pub latest: Option<String>,
    pub players: Vec<PlayerView>,
    /// Why there are no players.
    pub note: Option<String>,
}

/// A team found in the match data.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownTeam {
    pub profile: TeamProfile,
    pub games: u32,
    pub latest: String,
}

/// `team`'s profile from the loaded games, which are in playing order.
pub fn find_team(games: &[GameRecord], team: &str) -> Option<KnownTeam> {
    let id = TeamId(team.into());
    let records: Vec<&GameRecord> = games.iter().collect();
    let profile = TeamProfile::build(&records, &id)?;
    let theirs: Vec<&GameRecord> = games
        .iter()
        .filter(|g| g.game.valid && g.teams.iter().any(|(t, _, _)| t == &id))
        .collect();
    Some(KnownTeam {
        profile,
        games: u32::try_from(theirs.len()).unwrap_or(u32::MAX),
        latest: theirs.last().map(|g| g.date.clone())?,
    })
}

/// The forecast for the games after the one on screen, for the team on `side`.
#[derive(Clone, Copy)]
pub struct Later<'a> {
    pub forecast: &'a NextGames<'a>,
    pub side: Side,
    /// The game on screen, and whether its draft is complete.
    pub game: u8,
    pub done: bool,
    pub best_of: u8,
}

/// The panel for `team`, against the draft on screen.
pub fn team_view(
    team: &TeamRef,
    known: Option<&KnownTeam>,
    status: &GamesStatus,
    state: &DraftState,
    series: Option<&Series>,
    later: Option<Later<'_>>,
    champions: &Champions,
) -> TeamView {
    let note = match (known, status.state) {
        (Some(_), _) => None,
        (None, GamesState::NoData) => Some("Teams need the match data (see Settings)."),
        (None, GamesState::Loading) => Some("Match data is still loading…"),
        (None, GamesState::Failed) => Some("The match data could not be read (see Settings)."),
        (None, GamesState::Ready) => Some("No games for this team."),
    };
    let players = known.map_or_else(Vec::new, |k| {
        k.profile
            .lineup()
            .iter()
            .map(|p| PlayerView {
                next: later.map_or_else(Vec::new, |l| next_games(p, l, champions)),
                ..player_view(p, state, series, champions)
            })
            .collect()
    });
    TeamView {
        team: team.clone(),
        games: known.map_or(0, |k| k.games),
        latest: known.map(|k| k.latest.clone()),
        players,
        note: note.map(str::to_string),
    }
}

fn next_games(p: &PlayerPool, later: Later<'_>, champions: &Champions) -> Vec<NextGameView> {
    let Some(role) = p.role else {
        return Vec::new();
    };
    (later.game + 1..=later.best_of)
        .map(|game| {
            let ahead = game - later.game;
            let odds = later.forecast.odds(later.side, role, ahead);
            let top = odds.first().map_or(1.0, |(_, x)| *x);
            let likely = |(c, x): &(&ChampionId, f32)| {
                let name = name_of(champions, c);
                let text = match p.champions.iter().find(|e| e.champion == **c) {
                    Some(e) => {
                        let record = record(e.picks, p.games, e.wins, e.known_results);
                        format!("{name}: picked in {record}")
                    }
                    None => format!("{name}: not in the player's latest {} games", p.games),
                };
                NextPickView {
                    champion: c.0.clone(),
                    name,
                    likely: (100.0 * x / top).round() as u8,
                    text,
                }
            };
            NextGameView {
                game,
                before: ahead - u8::from(later.done),
                champions: odds.iter().take(LIKELY).map(likely).collect(),
            }
        })
        .collect()
}

fn player_view(
    p: &PlayerPool,
    state: &DraftState,
    series: Option<&Series>,
    champions: &Champions,
) -> PlayerView {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let left = p
        .champions
        .iter()
        .filter(|e| !state.is_unavailable(&e.champion))
        .count();
    PlayerView {
        name: p.name.clone(),
        role: p.role,
        games: p.games,
        champions: p
            .champions
            .iter()
            .take(SHOWN)
            .map(|e| {
                let name = name_of(champions, &e.champion);
                let gone = why_gone(&e.champion, state, series);
                let record = record(e.picks, p.games, e.wins, e.known_results);
                let now = gone
                    .as_ref()
                    .map_or_else(String::new, |(_, now)| format!(". {now}"));
                PoolChampionView {
                    text: format!("{name}: picked in {record}{now}"),
                    name,
                    champion: e.champion.0.clone(),
                    picks: e.picks,
                    wins: e.wins,
                    gone: gone.map(|(tag, _)| tag),
                }
            })
            .collect(),
        left: count(left),
        total: count(p.champions.len()),
        next: Vec::new(),
    }
}

/// "7 of 40 games, won 4", saying so when not every result is known.
pub(crate) fn record(picks: u32, games: u32, wins: u32, known_results: u32) -> String {
    let won = match known_results {
        0 => String::new(),
        n if n == picks => format!(", won {wins}"),
        n => format!(", won {wins} of the {n} with a known result"),
    };
    format!("{picks} of {games} games{won}")
}

/// Why nobody can pick `c` any more, as a tag and as a sentence.
fn why_gone(
    c: &ChampionId,
    state: &DraftState,
    series: Option<&Series>,
) -> Option<(String, String)> {
    let same = |tag: &str| (tag.to_string(), format!("{tag} now"));
    if let Some(a) = state.actions.iter().find(|a| &a.champion == c) {
        return Some(same(match a.kind {
            ActionKind::Ban => "Banned",
            ActionKind::Pick => "Picked",
        }));
    }
    state.locked.contains(c).then(|| {
        let game = series.and_then(|s| s.used().into_iter().find(|u| &u.champion == c));
        game.map_or_else(
            || same("Locked"),
            |u| {
                let tag = format!("Game {}", u.game);
                let text = format!("Locked since game {}", u.game);
                (tag, text)
            },
        )
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::game;
    use core_model::Side;

    /// RED's bot laner picks these, one per game; RED wins the first.
    fn games(picks: &[&str]) -> Vec<GameRecord> {
        picks
            .iter()
            .zip(1u8..)
            .map(|(champ, n)| {
                let winner = if n == 1 { Side::Red } else { Side::Blue };
                let date = format!("2026-01-{n:02}");
                let mut g = game(n, "LCS", &date, "BLUE", "RED", winner);
                g.participants[1].role = Some(Role::Bot);
                g.participants[1].champion = ChampionId((*champ).into());
                g
            })
            .collect()
    }

    fn view(known: &KnownTeam, state: &DraftState, series: Option<&Series>) -> TeamView {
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
        team_view(&team, Some(known), &status, state, series, None, &c)
    }

    #[test]
    fn a_team_is_found_with_all_its_games_and_latest_date() {
        let mut games = games(&["Jinx", "Jinx", "Ezreal"]);
        games[2].game.valid = false;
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
        let mut series = Series::new(3).unwrap();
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
            c.gone.clone()
        };
        assert_eq!(why("Jinx").as_deref(), Some("Banned"));
        assert_eq!(why("Varus").as_deref(), Some("Picked"));
        assert_eq!(why("Ezreal").as_deref(), Some("Game 1"));
        assert_eq!(jinx.text, "Jinx: picked in 2 of 8 games, won 1. Banned now");
        let ezreal = p.champions.iter().find(|c| c.champion == "Ezreal").unwrap();
        assert!(ezreal.text.ends_with(". Locked since game 1"));
        assert_eq!(why("Ashe"), None);
        assert_eq!((p.left, p.total), (4, 7));
        assert_eq!(v.note, None);
    }

    #[test]
    fn a_record_says_what_is_known_of_the_results() {
        assert_eq!(record(7, 40, 4, 7), "7 of 40 games, won 4");
        assert_eq!(
            record(7, 40, 4, 6),
            "7 of 40 games, won 4 of the 6 with a known result"
        );
        assert_eq!(record(2, 5, 0, 0), "2 of 5 games");
    }
}

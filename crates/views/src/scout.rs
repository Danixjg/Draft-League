//! Scout screen view model: one team's most-picked and most-banned champions and how
//! often, and when, it takes each objective first. Filters: event and date range.

use crate::draft_view::name_of;
use crate::stages::{stages, StageView};
use crate::team_view::{record, TeamRef};
use champions::Champions;
use core_model::{ActionKind, ChampionId, GameRecord, ObjectiveKind, Side, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn label(kind: ObjectiveKind) -> &'static str {
    match kind {
        ObjectiveKind::FirstBlood => "First blood",
        ObjectiveKind::VoidGrubs => "Void grubs",
        ObjectiveKind::Dragon => "Dragon",
        ObjectiveKind::RiftHerald => "Rift Herald",
        ObjectiveKind::Tower => "Tower",
        ObjectiveKind::Baron => "Baron",
    }
}

/// Game time in seconds → "8:15".
fn clock(t: u32) -> String {
    format!("{}:{:02}", t / 60, t % 60)
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, Default, PartialEq, Eq)]
pub struct ScoutFilter {
    pub event: Option<String>,
    /// Inclusive `YYYY-MM-DD` bounds.
    pub from: Option<String>,
    pub to: Option<String>,
}

impl ScoutFilter {
    fn keeps(&self, g: &GameRecord) -> bool {
        self.event.as_ref().is_none_or(|e| &g.event == e)
            && self
                .from
                .as_ref()
                .is_none_or(|f| g.date.as_str() >= f.as_str())
            && self
                .to
                .as_ref()
                .is_none_or(|t| g.date.as_str() <= t.as_str())
    }
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct TeamOption {
    pub id: String,
    pub name: String,
    pub games: u32,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ChampionCount {
    pub champion: String,
    pub name: String,
    pub count: u32,
    /// Share of the team's games, in percent.
    pub share: i32,
    /// Wins when picked (picks only).
    pub wins: u32,
    /// Picks whose game has a known result, the denominator of the win rate
    /// (picks only; 0 for bans).
    pub known_results: u32,
    /// The same as a sentence.
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ObjectiveRow {
    pub objective: String,
    /// Share of games where this team took it first, in percent.
    pub taken_first: i32,
    /// Median time of the first one (either team), "8:15", and in seconds.
    pub median: String,
    pub median_seconds: u32,
    pub sample: u32,
    /// The same as a sentence.
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ScoutView {
    pub team: TeamOption,
    pub games: u32,
    pub wins: u32,
    /// Games with a known result, the denominator of the win rate.
    pub known_results: u32,
    pub blue_games: u32,
    /// Games in which this team drafted first.
    pub first_games: u32,
    pub events: Vec<String>,
    pub most_picked: Vec<ChampionCount>,
    pub most_banned: Vec<ChampionCount>,
    /// Champions the opponents banned against this team.
    pub banned_against: Vec<ChampionCount>,
    /// How its drafts change from game 1 to the last games of a series.
    pub stages: Vec<StageView>,
    pub objectives: Vec<ObjectiveRow>,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamesState {
    /// No GRID data folder is set or found.
    NoData,
    Loading,
    Ready,
    Failed,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct GamesStatus {
    pub state: GamesState,
    pub games: u32,
    /// What went wrong, or what the games lack: series that could not be read, and
    /// champions that this app doesn't know.
    pub message: Option<String>,
}

/// What the Scout screen needs before a team is chosen.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ScoutIndex {
    pub status: GamesStatus,
    /// Most games first.
    pub teams: Vec<TeamOption>,
    pub events: Vec<String>,
    /// The team to open on: the one being prepared for, else the first.
    pub open_on: Option<String>,
    /// Our own team, which nobody prepares against.
    pub us: Option<String>,
}

pub fn scout_index(
    games: &[GameRecord],
    status: GamesStatus,
    us: Option<TeamRef>,
    opponent: Option<&TeamRef>,
) -> ScoutIndex {
    let teams = teams(games);
    let prepared = teams
        .iter()
        .find(|t| opponent.is_some_and(|o| o.id == t.id));
    let open_on = prepared.or(teams.first()).map(|t| t.id.clone());
    ScoutIndex {
        status,
        teams,
        events: events(games),
        open_on,
        us: us.map(|t| t.id),
    }
}

/// Whose coaches this is for, as its team name starts whoever sponsors it.
pub const HOME_TEAM: &str = "Cloud9";

/// The club `name`, as it was called in its latest game, and the team it played then.
fn latest_game(games: &[GameRecord], name: &str) -> Option<[TeamRef; 2]> {
    let played = games.iter().filter_map(|g| {
        let [a, b] = &g.teams;
        match (a.1.starts_with(name), b.1.starts_with(name)) {
            (true, _) => Some((&g.date, [a, b])),
            (_, true) => Some((&g.date, [b, a])),
            _ => None,
        }
    });
    let (_, teams) = played.max_by_key(|(date, _)| *date)?;
    Some(teams.map(|(id, name, _)| TeamRef {
        id: id.0.clone(),
        name: name.clone(),
    }))
}

/// The team of the club `name`, whoever sponsors it that season.
pub fn club(games: &[GameRecord], name: &str) -> Option<TeamRef> {
    latest_game(games, name).map(|[us, _]| us)
}

/// The team that the club `name` played last.
pub fn last_opponent(games: &[GameRecord], name: &str) -> Option<TeamRef> {
    latest_game(games, name).map(|[_, them]| them)
}

const TOP: usize = 10;

fn usable(g: &GameRecord) -> bool {
    g.game.valid
}

/// Every team with its number of (valid) games, most games first.
pub fn teams(games: &[GameRecord]) -> Vec<TeamOption> {
    let mut by_id: BTreeMap<TeamId, (String, u32)> = BTreeMap::new();
    for g in games.iter().filter(|g| usable(g)) {
        for (id, name, _) in &g.teams {
            let e = by_id.entry(id.clone()).or_insert_with(|| (name.clone(), 0));
            e.1 += 1;
        }
    }
    let mut out: Vec<TeamOption> = by_id
        .into_iter()
        .map(|(id, (name, games))| TeamOption {
            id: id.0,
            name,
            games,
        })
        .collect();
    out.sort_by(|a, b| b.games.cmp(&a.games).then(a.name.cmp(&b.name)));
    out
}

/// Distinct events, in first-seen order.
pub fn events(games: &[GameRecord]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in games {
        if !out.contains(&g.event) {
            out.push(g.event.clone());
        }
    }
    out
}

#[derive(Default)]
pub(crate) struct Tally {
    pub count: u32,
    pub wins: u32,
    pub known_results: u32,
}

/// `what` was done with each champion: "picked", "banned", ….
pub(crate) fn counts(
    map: BTreeMap<ChampionId, Tally>,
    what: &str,
    games: u32,
    champions: &Champions,
) -> Vec<ChampionCount> {
    let mut v: Vec<ChampionCount> = map
        .into_iter()
        .map(|(c, tally)| (name_of(champions, &c), c, tally))
        .map(|(name, c, tally)| ChampionCount {
            text: format!(
                "{name}: {what} in {}",
                record(tally.count, games, tally.wins, tally.known_results)
            ),
            name,
            champion: c.0,
            count: tally.count,
            share: if games == 0 {
                0
            } else {
                ((tally.count as f32 / games as f32) * 100.0).round() as i32
            },
            wins: tally.wins,
            known_results: tally.known_results,
        })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    v.truncate(TOP);
    v
}

fn median(mut v: Vec<u32>) -> Option<u32> {
    v.sort_unstable();
    v.get(v.len() / 2).copied()
}

pub fn scout_view(
    games: &[GameRecord],
    team: &str,
    filter: &ScoutFilter,
    champions: &Champions,
) -> Option<ScoutView> {
    let team_id = TeamId(team.into());
    let ours: Vec<(&GameRecord, Side)> = games
        .iter()
        .filter(|g| usable(g) && filter.keeps(g))
        .filter_map(|g| {
            g.teams
                .iter()
                .find(|(id, _, _)| id == &team_id)
                .map(|(_, _, side)| (g, *side))
        })
        .collect();
    let name = games
        .iter()
        .flat_map(|g| g.teams.iter())
        .find(|(id, _, _)| id == &team_id)
        .map(|(_, n, _)| n.clone())?;
    let n = u32::try_from(ours.len()).unwrap_or(u32::MAX);

    let mut picks: BTreeMap<ChampionId, Tally> = BTreeMap::new();
    let mut bans: BTreeMap<ChampionId, Tally> = BTreeMap::new();
    let mut against: BTreeMap<ChampionId, Tally> = BTreeMap::new();
    let mut wins = 0;
    let mut known_results = 0;
    let mut blue = 0;
    let mut first = 0;
    let mut firsts: BTreeMap<ObjectiveKind, (u32, Vec<u32>)> = BTreeMap::new();
    for (g, side) in &ours {
        let won = g.winner == Some(*side);
        let known = u32::from(g.winner.is_some());
        wins += u32::from(won);
        known_results += known;
        blue += u32::from(*side == Side::Blue);
        // The first pick tells: a skipped first ban isn't in the data.
        let mut actions = g.draft.actions.iter();
        let pick = actions.find(|a| a.kind == ActionKind::Pick);
        first += u32::from(pick.is_some_and(|a| a.side == *side));
        for a in &g.draft.actions {
            let entry = match (a.kind, a.side == *side) {
                (ActionKind::Pick, true) => picks.entry(a.champion.clone()).or_default(),
                (ActionKind::Ban, true) => bans.entry(a.champion.clone()).or_default(),
                (ActionKind::Ban, false) => against.entry(a.champion.clone()).or_default(),
                (ActionKind::Pick, false) => continue,
            };
            entry.count += 1;
            if a.kind == ActionKind::Pick {
                entry.wins += u32::from(won);
                entry.known_results += known;
            }
        }
        for f in &g.firsts {
            let e = firsts.entry(f.kind).or_default();
            e.0 += u32::from(f.side == *side);
            e.1.push(f.t);
        }
    }
    let objectives: Vec<ObjectiveRow> = firsts
        .into_iter()
        .map(|(k, (ours_first, times))| {
            let sample = u32::try_from(times.len()).unwrap_or(u32::MAX);
            let median_seconds = median(times).unwrap_or(0);
            let median = clock(median_seconds);
            ObjectiveRow {
                objective: label(k).into(),
                taken_first: ((ours_first as f32 / sample.max(1) as f32) * 100.0).round() as i32,
                text: format!(
                    "{}: they took the first one in {ours_first} of {sample} games. It usually falls at {median}",
                    label(k)
                ),
                sample,
                median,
                median_seconds,
            }
        })
        .collect();
    Some(ScoutView {
        team: TeamOption {
            id: team.into(),
            name,
            games: n,
        },
        games: n,
        wins,
        known_results,
        blue_games: blue,
        first_games: first,
        events: events(games),
        most_picked: counts(picks, "picked", n, champions),
        most_banned: counts(bans, "banned", n, champions),
        banned_against: counts(against, "banned against them", n, champions),
        stages: stages(games, &team_id, |g| filter.keeps(g), champions),
        objectives,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::game;
    use core_model::FirstObjective;

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    #[test]
    fn scout_opens_on_the_team_being_prepared_for() {
        let games = vec![
            game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue),
            game(2, "LCS", "2026-01-11", "C9", "FLY", Side::Blue),
        ];
        let ready = || GamesStatus {
            state: GamesState::Ready,
            games: 2,
            message: None,
        };
        let open_on =
            |opponent: Option<&TeamRef>| scout_index(&games, ready(), None, opponent).open_on;
        let team = |id: &str| TeamRef {
            id: id.into(),
            name: id.into(),
        };
        assert_eq!(open_on(None).as_deref(), Some("C9"), "most games");
        assert_eq!(open_on(Some(&team("TL"))).as_deref(), Some("TL"));
        assert_eq!(open_on(Some(&team("gone"))).as_deref(), Some("C9"));
        assert_eq!(scout_index(&[], ready(), None, None).open_on, None);
        let us = scout_index(&games, ready(), Some(team("FLY")), None).us;
        assert_eq!(us.as_deref(), Some("FLY"));
    }

    #[test]
    fn the_last_opponent_is_the_other_team_of_the_latest_game() {
        let mut games = vec![
            game(1, "LCS", "2026-02-10", "FLY", "C9", Side::Blue),
            game(2, "LCS", "2026-01-11", "C9", "TL", Side::Blue),
            game(3, "LCS", "2026-03-01", "TL", "FLY", Side::Blue),
        ];
        games[0].teams[1].1 = "Cloud9 Kia".into();
        games[1].teams[0].1 = "Cloud9".into();
        assert_eq!(last_opponent(&games, "Cloud9").unwrap().id, "FLY");
        assert_eq!(last_opponent(&games, "T1"), None);
        // Under the name of its latest sponsor.
        assert_eq!(club(&games, "Cloud9").unwrap().name, "Cloud9 Kia");
        assert_eq!(club(&games, "T1"), None);
    }

    #[test]
    fn counts_picks_bans_and_bans_against_from_either_side() {
        let games = vec![
            game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue),
            game(2, "LCS", "2026-01-17", "TL", "C9", Side::Blue),
        ];
        let v = scout_view(&games, "C9", &ScoutFilter::default(), &champs()).unwrap();
        assert_eq!((v.games, v.wins, v.blue_games), (2, 1, 1));
        assert_eq!(v.first_games, 1, "blue drafts first in both");
        assert_eq!(v.team.name, "Team C9");
        assert_eq!(v.known_results, 2);
        assert!(v.most_picked.iter().all(|pick| pick.known_results == 1));
        // Blue in game 1 (picked K'Sante, banned Azir), red in game 2 (Jinx, Ahri).
        let names = |c: &[ChampionCount]| {
            c.iter()
                .map(|x| (x.name.clone(), x.count, x.share))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&v.most_picked),
            vec![("Jinx".into(), 1, 50), ("K'Sante".into(), 1, 50)]
        );
        assert_eq!(
            names(&v.most_banned),
            vec![("Ahri".into(), 1, 50), ("Azir".into(), 1, 50)]
        );
        assert_eq!(
            v.most_picked
                .iter()
                .find(|c| c.champion == "KSante")
                .unwrap()
                .wins,
            1
        );
        assert_eq!(
            v.most_picked
                .iter()
                .find(|c| c.champion == "Jinx")
                .unwrap()
                .wins,
            0
        );
        assert_eq!(v.banned_against.len(), 2);
        assert!(v.objectives.is_empty());
        assert_eq!(
            (v.stages.len(), v.stages[0].games),
            (1, 2),
            "both are game 1"
        );
    }

    #[test]
    fn unknown_results_count_for_drafts_but_not_win_rates() {
        let mut unknown = game(3, "LCS", "2026-01-03", "C9", "TL", Side::Blue);
        unknown.winner = None;
        let games = [
            game(1, "LCS", "2026-01-01", "C9", "TL", Side::Blue),
            game(2, "LCS", "2026-01-02", "C9", "TL", Side::Red),
            unknown,
        ];
        let c = champs();
        let v = scout_view(&games, "C9", &ScoutFilter::default(), &c).unwrap();
        assert_eq!((v.games, v.known_results, v.wins), (3, 2, 1));
        let pick = &v.most_picked[0];
        assert_eq!((pick.count, pick.known_results, pick.wins), (3, 2, 1));
        assert_eq!(
            pick.text,
            "K'Sante: picked in 3 of 3 games, won 1 of the 2 with a known result"
        );
        assert_eq!(v.most_banned[0].text, "Azir: banned in 3 of 3 games");
        assert_eq!(pick.share, 100);
        assert_eq!(v.most_banned[0].count, 3);
        assert_eq!(v.banned_against[0].count, 3);

        let v = scout_view(&games[2..], "C9", &ScoutFilter::default(), &c).unwrap();
        assert_eq!((v.games, v.known_results), (1, 0));
        assert_eq!(v.most_picked[0].known_results, 0);
    }

    #[test]
    fn filters_by_event_and_date_range() {
        let games = vec![
            game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue),
            game(2, "MSI", "2026-05-01", "C9", "G2", Side::Red),
            game(3, "LCS", "2026-02-01", "C9", "FLY", Side::Blue),
        ];
        let c = champs();
        let f = ScoutFilter {
            event: Some("LCS".into()),
            ..Default::default()
        };
        assert_eq!(scout_view(&games, "C9", &f, &c).unwrap().games, 2);
        let f = ScoutFilter {
            event: None,
            from: Some("2026-01-15".into()),
            to: Some("2026-03-01".into()),
        };
        assert_eq!(scout_view(&games, "C9", &f, &c).unwrap().games, 1);
        assert_eq!(events(&games), vec!["LCS", "MSI"]);
        assert!(scout_view(&games, "NOPE", &f, &c).is_none());
    }

    #[test]
    fn teams_are_listed_by_game_count_and_invalid_games_are_skipped() {
        let mut bad = game(3, "LCS", "2026-02-01", "TL", "FLY", Side::Blue);
        bad.game.valid = false;
        let games = vec![
            game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue),
            game(2, "LCS", "2026-01-17", "C9", "FLY", Side::Blue),
            bad,
        ];
        let t = teams(&games);
        assert_eq!(
            t.iter()
                .map(|t| (t.id.as_str(), t.games))
                .collect::<Vec<_>>(),
            vec![("C9", 2), ("FLY", 1), ("TL", 1)]
        );
    }

    #[test]
    fn first_objectives_count_the_teams_own_side_in_each_game() {
        let first = |kind, t, side| FirstObjective { kind, t, side };
        // C9 is blue in game 1 and red in game 2, and takes the first dragon in both.
        let mut one = game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue);
        one.firsts = vec![
            first(ObjectiveKind::FirstBlood, 200, Side::Red),
            first(ObjectiveKind::Dragon, 330, Side::Blue),
        ];
        let mut two = game(2, "LCS", "2026-01-17", "TL", "C9", Side::Red);
        two.firsts = vec![first(ObjectiveKind::Dragon, 450, Side::Red)];
        let v = scout_view(&[one, two], "C9", &ScoutFilter::default(), &champs()).unwrap();
        let rows: Vec<_> = v
            .objectives
            .iter()
            .map(|o| {
                (
                    o.objective.as_str(),
                    o.taken_first,
                    o.median.as_str(),
                    o.sample,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [("First blood", 0, "3:20", 1), ("Dragon", 100, "7:30", 2)]
        );
        let dragon = &v.objectives[1];
        assert_eq!(dragon.median_seconds, 450);
        assert_eq!(
            dragon.text,
            "Dragon: they took the first one in 2 of 2 games. It usually falls at 7:30"
        );
    }
}

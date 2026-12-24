//! Scout screen view model: one team's most-picked and most-banned champions and how
//! often, and when, it takes each objective first. Filters: event and date range.

use champions::Champions;
use core_model::{ActionKind, ChampionId, GameRecord, ObjectiveKind, Side, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One game with what the series index adds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScoutGame {
    pub record: GameRecord,
    pub event: String,
    /// `YYYY-MM-DD` (from the series' scheduled start).
    pub date: String,
}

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
    fn keeps(&self, g: &ScoutGame) -> bool {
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
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ObjectiveRow {
    pub objective: String,
    /// Share of games where this team took it first, in percent.
    pub taken_first: i32,
    /// Median time of the first one (either team), "8:15".
    pub median: String,
    pub sample: u32,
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
    pub objectives: Vec<ObjectiveRow>,
}

/// What the Scout screen needs before a team is chosen.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ScoutIndex {
    pub status: crate::games::GamesStatus,
    pub teams: Vec<TeamOption>,
    pub events: Vec<String>,
}

const TOP: usize = 10;

fn usable(g: &ScoutGame) -> bool {
    g.record.game.valid
}

/// Every team with its number of (valid) games, most games first.
pub fn teams(games: &[ScoutGame]) -> Vec<TeamOption> {
    let mut by_id: BTreeMap<TeamId, (String, u32)> = BTreeMap::new();
    for g in games.iter().filter(|g| usable(g)) {
        for (id, name, _) in &g.record.teams {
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
pub fn events(games: &[ScoutGame]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in games {
        if !out.contains(&g.event) {
            out.push(g.event.clone());
        }
    }
    out
}

#[derive(Default)]
struct Tally {
    count: u32,
    wins: u32,
    known_results: u32,
}

fn counts(
    map: BTreeMap<ChampionId, Tally>,
    games: u32,
    champions: &Champions,
) -> Vec<ChampionCount> {
    let mut v: Vec<ChampionCount> = map
        .into_iter()
        .map(|(c, tally)| ChampionCount {
            name: champions
                .by_id(&c)
                .map_or_else(|| c.0.clone(), |x| x.name.clone()),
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
    games: &[ScoutGame],
    team: &str,
    filter: &ScoutFilter,
    champions: &Champions,
) -> Option<ScoutView> {
    let team_id = TeamId(team.into());
    let ours: Vec<(&ScoutGame, Side)> = games
        .iter()
        .filter(|g| usable(g) && filter.keeps(g))
        .filter_map(|g| {
            g.record
                .teams
                .iter()
                .find(|(id, _, _)| id == &team_id)
                .map(|(_, _, side)| (g, *side))
        })
        .collect();
    let name = games
        .iter()
        .flat_map(|g| g.record.teams.iter())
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
        let won = g.record.winner == Some(*side);
        let known = u32::from(g.record.winner.is_some());
        wins += u32::from(won);
        known_results += known;
        blue += u32::from(*side == Side::Blue);
        // The first pick tells: a skipped first ban isn't in the data.
        let mut actions = g.record.draft.actions.iter();
        let pick = actions.find(|a| a.kind == ActionKind::Pick);
        first += u32::from(pick.is_some_and(|a| a.side == *side));
        for a in &g.record.draft.actions {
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
        for f in &g.record.firsts {
            let e = firsts.entry(f.kind).or_default();
            e.0 += u32::from(f.side == *side);
            e.1.push(f.t);
        }
    }
    let objectives: Vec<ObjectiveRow> = firsts
        .into_iter()
        .map(|(k, (ours_first, times))| ObjectiveRow {
            objective: label(k).into(),
            taken_first: ((ours_first as f32 / times.len().max(1) as f32) * 100.0).round() as i32,
            sample: u32::try_from(times.len()).unwrap_or(u32::MAX),
            median: median(times).map(clock).unwrap_or_default(),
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
        most_picked: counts(picks, n, champions),
        most_banned: counts(bans, n, champions),
        banned_against: counts(against, n, champions),
        objectives,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod tests {
    use super::*;
    use core_model::{
        Draft, DraftAction, FirstObjective, GameId, GameRef, Participant, PlayerId, SeriesId,
    };

    pub(crate) fn game(
        n: u8,
        event: &str,
        date: &str,
        blue: &str,
        red: &str,
        winner: Side,
    ) -> ScoutGame {
        let act = |seq: u8, side, kind, c: &str| DraftAction {
            seq,
            side,
            kind,
            champion: ChampionId(c.into()),
            team: None,
        };
        let player = |p: &str, side, c: &str| Participant {
            player: PlayerId(p.into()),
            name: p.into(),
            team: TeamId(if side == Side::Blue { blue } else { red }.into()),
            side,
            champion: ChampionId(c.into()),
            role: None,
        };
        ScoutGame {
            record: GameRecord {
                game: GameRef {
                    series_id: SeriesId(format!("s{n}")),
                    game_id: GameId(format!("g{n}")),
                    game_number: 1,
                    session: 1,
                    valid: true,
                },
                patch: None,
                teams: [
                    (TeamId(blue.into()), format!("Team {blue}"), Side::Blue),
                    (TeamId(red.into()), format!("Team {red}"), Side::Red),
                ],
                draft: Draft {
                    actions: vec![
                        act(0, Side::Blue, ActionKind::Ban, "Azir"),
                        act(1, Side::Red, ActionKind::Ban, "Ahri"),
                        act(2, Side::Blue, ActionKind::Pick, "KSante"),
                        act(3, Side::Red, ActionKind::Pick, "Jinx"),
                    ],
                },
                participants: vec![
                    player("b1", Side::Blue, "KSante"),
                    player("r1", Side::Red, "Jinx"),
                ],
                winner: Some(winner),
                firsts: vec![],
            },
            event: event.into(),
            date: date.into(),
        }
    }

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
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
    }

    #[test]
    fn unknown_results_count_for_drafts_but_not_win_rates() {
        let mut unknown = game(3, "LCS", "2026-01-03", "C9", "TL", Side::Blue);
        unknown.record.winner = None;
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
        bad.record.game.valid = false;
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
        one.record.firsts = vec![
            first(ObjectiveKind::FirstBlood, 200, Side::Red),
            first(ObjectiveKind::Dragon, 330, Side::Blue),
        ];
        let mut two = game(2, "LCS", "2026-01-17", "TL", "C9", Side::Red);
        two.record.firsts = vec![first(ObjectiveKind::Dragon, 450, Side::Red)];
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
    }
}

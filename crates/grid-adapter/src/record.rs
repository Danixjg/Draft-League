//! One series feed -> `GameRecord`s, per feed session.
//!
//! Drafts come from `team-picked-character` / `team-banned-character` in event
//! order; `team-!picked-character` / `team-!banned-character` undo the latest
//! matching action of a game that hasn't started. Teams, sides, participants and
//! winner come from the last full `seriesState` of the session. Roles are inferred per
//! team ([`crate::roles`]), first objectives read by [`crate::firsts`] and how the game went
//! by [`crate::course`]. Games rolled back with
//! `series-!started-game`, or missing from that final state, are dropped.

use crate::course::{CourseLog, TeamGold};
use crate::envelope::{Event, FeedReader};
use crate::error::GridError;
use crate::firsts::{parse_side, Firsts};
use crate::roles::{apart, assign, RoleEvidence, LANING_WINDOW};
use champions::Champions;
use core_model::{
    ActionKind, ChampionId, Draft, DraftAction, GameId, GameRecord, GameRef, Participant, PlayerId,
    SeriesId, Side, TeamId,
};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::BufRead;

/// Everything read from one series feed.
#[derive(Clone, Debug)]
pub struct SeriesData {
    pub series_id: SeriesId,
    pub sessions: Vec<SessionData>,
    /// GRID champion names `champions::resolve_name` didn't know -> how many of the games
    /// have them. The games are without their picks, their bans and who played them.
    pub unresolved_champions: BTreeMap<String, u32>,
}

#[derive(Clone, Debug)]
pub struct SessionData {
    pub session: u8,
    /// GRID's `valid` at the end of the session.
    pub valid: bool,
    pub games: Vec<GameRecord>,
}

impl SeriesData {
    pub fn games(&self) -> impl Iterator<Item = &GameRecord> {
        self.sessions.iter().flat_map(|s| s.games.iter())
    }

    pub fn into_games(self) -> impl Iterator<Item = GameRecord> {
        self.sessions.into_iter().flat_map(|s| s.games.into_iter())
    }
}

#[derive(Deserialize)]
struct LightState {
    #[serde(default)]
    games: Vec<LightGame>,
}

#[derive(Deserialize)]
struct LightGame {
    id: Option<String>,
    clock: Option<LightClock>,
    teams: Option<Vec<TeamGold>>,
}

#[derive(Deserialize)]
struct LightClock {
    #[serde(rename = "currentSeconds")]
    current_seconds: Option<f64>,
}

/// The parts of a partial state role inference reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleState {
    games: Option<Vec<RoleGame>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleGame {
    id: Option<String>,
    teams: Option<Vec<RoleTeam>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleTeam {
    players: Option<Vec<RolePlayer>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RolePlayer {
    id: Option<String>,
    position: Option<RolePos>,
    inventory: Option<RoleInventory>,
}

#[derive(Deserialize, Default)]
struct RolePos {
    x: f64,
    y: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RoleInventory {
    items: Option<Vec<NamedState>>,
}

#[derive(Deserialize, Default)]
struct NamedState {
    name: Option<String>,
}

#[derive(PartialEq)]
struct RawDraft {
    kind: ActionKind,
    team: String,
    champion_name: String,
}

#[derive(Default)]
struct GameAcc {
    draft: Vec<RawDraft>,
    clock: u32,
    firsts: Firsts,
    course: CourseLog,
    won_team: Option<String>,
    roles: HashMap<String, RoleEvidence>,
    /// Player positions per event in the laning window.
    laning: Vec<HashMap<String, (f64, f64)>>,
    /// `series-started-game` seen: the draft is over.
    started: bool,
}

#[derive(Default)]
struct SessionAcc {
    order: Vec<String>,
    games: HashMap<String, GameAcc>,
    rolled_back: HashSet<String>,
    /// The game of the latest state: later events without a state belong to it.
    on: Option<String>,
    /// Kept as text: only the last one is needed, and parsing each full state took
    /// about 40% of the reading time.
    last_full: Option<Box<RawValue>>,
}

impl SessionAcc {
    fn game(&mut self, id: &str) -> &mut GameAcc {
        if !self.games.contains_key(id) {
            self.order.push(id.to_string());
        }
        self.games.entry(id.to_string()).or_default()
    }

    fn apply(&mut self, e: &Event, envelope: u64) -> Result<(), GridError> {
        let mut current: Option<String> = None;
        if let Some(raw) = &e.series_state {
            if e.includes_full_state {
                self.last_full = Some(raw.clone());
            }
            let light: LightState = serde_json::from_str(raw.get()).map_err(GridError::State)?;
            for g in light.games {
                let Some(id) = g.id else { continue };
                let secs = g.clock.and_then(|c| c.current_seconds);
                let acc = self.game(&id);
                if let Some(s) = secs {
                    acc.clock = s.max(0.0) as u32;
                    acc.firsts.set_clock(s, envelope);
                    let teams = g.teams.as_deref().unwrap_or_default();
                    acc.course.read(s, envelope, teams);
                }
                current = Some(id);
            }
            self.on.clone_from(&current);
        }
        if let Some(game) = self.on.as_ref().and_then(|id| self.games.get_mut(id)) {
            game.firsts.apply(e);
            game.course.apply(e);
        }
        if let (Some(gid), Some(raw)) = (&current, &e.series_state) {
            let clock = self.games.get(gid).map_or(0, |g| g.clock);
            let laning = LANING_WINDOW.contains(&clock);
            if laning || e.kind.ends_with("-item") {
                let rs: RoleState = serde_json::from_str(raw.get()).map_err(GridError::State)?;
                let acc = self.game(gid);
                let mut snapshot = HashMap::new();
                let game = rs
                    .games
                    .into_iter()
                    .flatten()
                    .rfind(|g| g.id.as_ref() == Some(gid));
                for team in game.and_then(|g| g.teams).into_iter().flatten() {
                    for p in team.players.into_iter().flatten() {
                        let Some(pid) = p.id else { continue };
                        if let (true, Some(pos)) = (laning, &p.position) {
                            snapshot.insert(pid.clone(), (pos.x, pos.y));
                        }
                        let ev = acc.roles.entry(pid).or_default();
                        if let (true, Some(pos)) = (laning, p.position) {
                            ev.add_position(pos.x, pos.y);
                        }
                        for item in p.inventory.and_then(|i| i.items).into_iter().flatten() {
                            if let Some(name) = item.name {
                                ev.add_item(&name);
                            }
                        }
                    }
                }
                if !snapshot.is_empty() {
                    acc.laning.push(snapshot);
                }
            }
        }
        match e.kind.as_str() {
            "series-started-game" => {
                self.game(&e.target.id).started = true;
            }
            "series-!started-game" => {
                self.rolled_back.insert(e.target.id.clone());
            }
            "team-picked-character"
            | "team-banned-character"
            | "team-!picked-character"
            | "team-!banned-character" => {
                if let Some(gid) = current {
                    let name = e
                        .target
                        .state
                        .as_ref()
                        .and_then(|s| serde_json::from_str::<NamedState>(s.get()).ok())
                        .and_then(|s| s.name)
                        .unwrap_or_default();
                    let kind = if e.kind.ends_with("picked-character") {
                        ActionKind::Pick
                    } else {
                        ActionKind::Ban
                    };
                    let action = RawDraft {
                        kind,
                        team: e.actor.id.clone(),
                        champion_name: name,
                    };
                    let game = self.game(&gid);
                    if !e.kind.starts_with("team-!") {
                        game.draft.push(action);
                    } else if !game.started {
                        // An undo removes the latest matching action. Once the game has
                        // started, undos come from a rollback of the *next* game that GRID
                        // files under this one (seen in 2825045): ignored.
                        if let Some(i) = game.draft.iter().rposition(|d| *d == action) {
                            game.draft.remove(i);
                        }
                    }
                }
            }
            "team-won-game" => {
                let gid = e.target.id.clone();
                self.game(&gid).won_team = Some(e.actor.id.clone());
            }
            _ => {}
        }
        Ok(())
    }
}

fn side(v: &Value) -> Option<Side> {
    parse_side(v.as_str()?)
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

struct Builder<'a> {
    series_id: SeriesId,
    champions: &'a Champions,
    unresolved_champions: BTreeMap<String, u32>,
}

impl Builder<'_> {
    /// The champion GRID calls `name`; one the list doesn't have goes into `unknown`.
    fn champion(&self, name: &str, unknown: &mut BTreeSet<String>) -> Option<ChampionId> {
        if name.is_empty() {
            return None;
        }
        let found = self.champions.resolve_name(name).map(|c| c.id.clone());
        if found.is_none() {
            unknown.insert(name.to_string());
        }
        found
    }

    fn session(&mut self, session: u8, acc: SessionAcc) -> Result<SessionData, GridError> {
        let final_state: Value = match &acc.last_full {
            Some(raw) => serde_json::from_str(raw.get()).map_err(GridError::State)?,
            None => Value::Null,
        };
        let valid = final_state["valid"].as_bool().unwrap_or(false);
        let final_games: HashMap<&str, &Value> = final_state["games"]
            .as_array()
            .map(|gs| {
                gs.iter()
                    .filter_map(|g| Some((g["id"].as_str()?, g)))
                    .collect()
            })
            .unwrap_or_default();
        let mut games = Vec::new();
        for gid in &acc.order {
            if acc.rolled_back.contains(gid) {
                continue;
            }
            let (Some(fg), Some(ga)) = (final_games.get(gid.as_str()), acc.games.get(gid)) else {
                continue;
            };
            let number = u8::try_from(games.len() + 1).unwrap_or(u8::MAX);
            if let Some(mut record) = self.game(session, valid, number, gid, fg, ga) {
                for side in [Side::Blue, Side::Red] {
                    infer_roles(&mut record, side, fg, ga);
                }
                games.push(record);
            }
        }
        Ok(SessionData {
            session,
            valid,
            games,
        })
    }

    fn game(
        &mut self,
        session: u8,
        valid: bool,
        game_number: u8,
        gid: &str,
        fg: &Value,
        ga: &GameAcc,
    ) -> Option<GameRecord> {
        let teams_json = fg["teams"].as_array()?;
        let mut teams = Vec::new();
        for t in teams_json {
            teams.push((
                TeamId(str_of(&t["id"])),
                str_of(&t["name"]),
                side(&t["side"])?,
            ));
        }
        let teams: [(TeamId, String, Side); 2] = teams.try_into().ok()?;
        let side_of = |team: &str| teams.iter().find(|t| t.0 .0 == team).map(|t| t.2);

        let mut unknown = BTreeSet::new();
        let mut actions = Vec::new();
        for (seq, a) in ga.draft.iter().enumerate() {
            let Some(champion) = self.champion(&a.champion_name, &mut unknown) else {
                continue;
            };
            let Some(side) = side_of(&a.team) else {
                continue;
            };
            actions.push(DraftAction {
                seq: u8::try_from(seq).unwrap_or(u8::MAX),
                side,
                kind: a.kind,
                champion,
                team: Some(TeamId(a.team.clone())),
            });
        }

        let mut participants = Vec::new();
        for t in teams_json {
            let (Some(team_side), team) = (side(&t["side"]), TeamId(str_of(&t["id"]))) else {
                continue;
            };
            for p in t["players"].as_array().into_iter().flatten() {
                let player = PlayerId(str_of(&p["id"]));
                let Some(champion) = self.champion(champion_name(p), &mut unknown) else {
                    continue;
                };
                participants.push(Participant {
                    player,
                    name: str_of(&p["name"]),
                    team: team.clone(),
                    side: team_side,
                    champion,
                    role: None,
                });
            }
        }

        for name in unknown {
            *self.unresolved_champions.entry(name).or_default() += 1;
        }

        let winner = teams_json
            .iter()
            .find(|t| t["won"].as_bool() == Some(true))
            .and_then(|t| side(&t["side"]))
            .or_else(|| ga.won_team.as_deref().and_then(side_of));
        Some(GameRecord {
            game: GameRef {
                series_id: self.series_id.clone(),
                game_id: GameId(gid.to_string()),
                game_number,
                session,
                valid,
            },
            // The feed doesn't say: `GridSource` adds them from the index.
            event: String::new(),
            date: String::new(),
            patch: fg["titleVersion"]["name"].as_str().map(str::to_string),
            draft: Draft { actions },
            firsts: ga.firsts.finish(&teams, &participants),
            course: ga.course.finish(&teams, &participants),
            teams,
            participants,
            winner,
        })
    }
}

/// What a final-state player played, as GRID spells it; empty for one who didn't.
fn champion_name(p: &Value) -> &str {
    p["character"]["name"].as_str().unwrap_or_default()
}

/// `unitKills` count of `unit` for a final-state player.
fn unit_kills(p: &Value, unit: &str) -> f64 {
    p["unitKills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|u| u["unitName"].as_str() == Some(unit))
        .filter_map(|u| u["count"].as_f64())
        .sum()
}

/// Fills `role` for `side`'s participants; `None` when it didn't have exactly five players.
/// Whoever played an unknown champion isn't a participant, but still takes a role: what
/// tells the roles apart doesn't depend on the champion.
fn infer_roles(record: &mut GameRecord, want: Side, fg: &Value, ga: &GameAcc) -> Option<()> {
    let team = fg["teams"]
        .as_array()?
        .iter()
        .find(|t| side(&t["side"]) == Some(want))?;
    let everyone: Vec<&Value> = team["players"].as_array().into_iter().flatten().collect();
    let total = |unit: &str| -> f64 { everyone.iter().map(|p| unit_kills(p, unit)).sum() };
    let (neutral, minion) = (total("neutralMinion"), total("minion"));
    let share = |v: f64, t: f64| if t > 0.0 { v / t } else { 0.0 };
    let (ids, evidence): (Vec<&str>, Vec<RoleEvidence>) = everyone
        .iter()
        .filter(|p| !champion_name(p).is_empty())
        .map(|p| {
            let id = p["id"].as_str().unwrap_or_default();
            let mut ev = ga.roles.get(id).cloned().unwrap_or_default();
            for item in p["inventory"]["items"].as_array().into_iter().flatten() {
                if let Some(name) = item["name"].as_str() {
                    ev.add_item(name);
                }
            }
            ev.neutral_share = share(unit_kills(p, "neutralMinion"), neutral);
            ev.minion_share = share(unit_kills(p, "minion"), minion);
            (id, ev)
        })
        .unzip();
    let snapshots: Vec<[Option<(f64, f64)>; 5]> = if ids.len() == 5 {
        ga.laning
            .iter()
            .map(|snap| std::array::from_fn(|k| snap.get(ids[k]).copied()))
            .collect()
    } else {
        Vec::new()
    };
    let roles = assign(&evidence, &apart(&snapshots))?;
    for p in record.participants.iter_mut().filter(|p| p.side == want) {
        let place = ids.iter().position(|id| *id == p.player.0);
        p.role = place.map(|i| roles[i]);
    }
    Some(())
}

/// Reads one series feed into games, per feed session.
pub fn read_series<R: BufRead>(
    series_id: &str,
    reader: FeedReader<R>,
    champions: &Champions,
) -> Result<SeriesData, GridError> {
    let mut sessions: Vec<(u8, SessionAcc)> = Vec::new();
    for item in reader {
        let (session, env) = item?;
        if sessions.last().map(|s| s.0) != Some(session) {
            sessions.push((session, SessionAcc::default()));
        }
        let Some((_, acc)) = sessions.last_mut() else {
            continue;
        };
        for e in &env.events {
            acc.apply(e, env.sequence_number)?;
        }
    }
    let mut b = Builder {
        series_id: SeriesId(series_id.to_string()),
        champions,
        unresolved_champions: BTreeMap::new(),
    };
    let sessions = sessions
        .into_iter()
        .map(|(n, acc)| b.session(n, acc))
        .collect::<Result<Vec<_>, GridError>>()?;
    Ok(SeriesData {
        series_id: b.series_id,
        sessions,
        unresolved_champions: b.unresolved_champions,
    })
}

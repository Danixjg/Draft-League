//! The first time each early objective falls in a game, and who takes it.
//!
//! Kills are `*-killed-player`, monsters `*-killed-*TierNPC` and towers
//! `*-destroyed-tower`. GRID also sends `*-completed-slay*` and
//! `*-completed-destroyTower` for the same monster or tower; those are not read.

use crate::clock::Clock;
use crate::envelope::{Entity, Event};
use core_model::{FirstObjective, ObjectiveKind, Participant, Side, TeamId};
use serde::Deserialize;

/// What a kill or objective event says about who did it.
pub(crate) struct Taker {
    kind: String,
    id: String,
    side: Option<Side>,
    /// Whose tower or inhibitor was taken.
    owner: Option<Side>,
}

impl Taker {
    pub(crate) fn of(e: &Event) -> Self {
        Taker {
            kind: e.actor.kind.clone(),
            id: e.actor.id.clone(),
            side: state_side(&e.actor),
            // "blue-turret-mid-1"
            owner: e.target.id.split('-').next().and_then(parse_side),
        }
    }

    /// Their side, once the game's teams and players are known.
    pub(crate) fn side(
        &self,
        teams: &[(TeamId, String, Side)],
        players: &[Participant],
    ) -> Option<Side> {
        self.side
            .or_else(|| match self.kind.as_str() {
                "team" => teams.iter().find(|t| t.0 .0 == self.id).map(|t| t.2),
                _ => players
                    .iter()
                    .find(|p| p.player.0 == self.id)
                    .map(|p| p.side),
            })
            .or_else(|| self.owner.map(Side::opponent))
    }
}

struct Taken {
    what: ObjectiveKind,
    t: u32,
    by: Taker,
}

/// Collects a game's kills and objectives while its feed is read.
#[derive(Default)]
pub(crate) struct Firsts {
    clock: Clock,
    won: Option<u32>,
    taken: Vec<Taken>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EntityState {
    side: Option<String>,
}

pub(crate) fn parse_side(s: &str) -> Option<Side> {
    match s.to_ascii_lowercase().as_str() {
        "blue" => Some(Side::Blue),
        "red" => Some(Side::Red),
        _ => None,
    }
}

/// The side `entity`'s state says it is on.
pub(crate) fn state_side(entity: &Entity) -> Option<Side> {
    let state: EntityState = entity
        .state
        .as_deref()
        .and_then(|s| serde_json::from_str(s.get()).ok())
        .unwrap_or_default();
    state.side.as_deref().and_then(parse_side)
}

/// The objective `e` takes, if it is one worth tracking.
fn objective(e: &Event) -> Option<ObjectiveKind> {
    let (kind, id) = (e.kind.as_str(), e.target.id.as_str());
    if kind.ends_with("-killed-player") {
        // An execution (a tower, a monster) has no killer.
        return (e.actor.kind == "player").then_some(ObjectiveKind::FirstBlood);
    }
    if kind.ends_with("-destroyed-tower") {
        return Some(ObjectiveKind::Tower);
    }
    if !(kind.contains("-killed-") && kind.ends_with("TierNPC")) {
        return None;
    }
    match id {
        "baron" => Some(ObjectiveKind::Baron),
        "riftHerald" => Some(ObjectiveKind::RiftHerald),
        _ if id.starts_with("voidGrub") => Some(ObjectiveKind::VoidGrubs),
        _ if id.ends_with("Drake") => Some(ObjectiveKind::Dragon),
        _ => None,
    }
}

impl Firsts {
    pub(crate) fn set_clock(&mut self, seconds: f64, envelope: u64) {
        self.clock.set(seconds, envelope);
    }

    pub(crate) fn apply(&mut self, e: &Event) {
        let t = self.clock.seconds();
        if self.won.is_some_and(|won| t > won) {
            return;
        }
        if e.kind == "team-won-game" {
            self.won = Some(t);
        }
        let Some(what) = objective(e) else { return };
        self.taken.push(Taken {
            what,
            t,
            by: Taker::of(e),
        });
    }

    /// The first of each kind, once the game's teams and players are known.
    pub(crate) fn finish(
        &self,
        teams: &[(TeamId, String, Side)],
        players: &[Participant],
    ) -> Vec<FirstObjective> {
        let mut firsts: Vec<FirstObjective> = Vec::new();
        for taken in &self.taken {
            let Some(side) = taken.by.side(teams, players) else {
                continue;
            };
            let (kind, t) = (taken.what, taken.t);
            match firsts.iter_mut().find(|f| f.kind == kind) {
                Some(first) if first.t <= t => {}
                Some(first) => *first = FirstObjective { kind, t, side },
                None => firsts.push(FirstObjective { kind, t, side }),
            }
        }
        firsts.sort_by_key(|f| f.kind);
        firsts
    }
}

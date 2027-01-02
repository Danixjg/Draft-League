//! How a game went: gold, deaths and objectives ([`core_model::Course`]).
//!
//! Gold is each team's `totalMoneyEarned` in the series state. Every death is a
//! `*-killed-player`, also one by a tower or a monster. Monsters are
//! `player-killed-*TierNPC`, towers `*-destroyed-tower` and inhibitors
//! `*-destroyed-fortifier`.

use crate::clock::Clock;
use crate::envelope::Event;
use crate::firsts::{state_side, Taker};
use core_model::{Course, Death, Objective, Participant, Side, Taken, TeamId, COURSE_STEP_S};
use serde::Deserialize;

/// What a series state says a team has earned.
#[derive(Deserialize)]
pub(crate) struct TeamGold {
    id: Option<String>,
    #[serde(rename = "totalMoneyEarned")]
    earned: Option<f64>,
}

struct Died {
    t: u32,
    /// Their player id.
    id: String,
    side: Option<Side>,
    by: Taker,
}

struct Took {
    t: u32,
    what: Taken,
    by: Taker,
}

/// Collects a game's course while its feed is read.
#[derive(Default)]
pub(crate) struct CourseLog {
    clock: Clock,
    won: Option<u32>,
    /// The latest time read: how long a game nobody won was followed.
    latest: u32,
    /// The teams' ids, in the order of the gold below.
    teams: Vec<String>,
    /// The last reading.
    gold: Option<[u32; 2]>,
    /// The steps before the time of the last reading.
    steps: Vec<[u32; 2]>,
    deaths: Vec<Died>,
    objectives: Vec<Took>,
}

/// The objective `e` takes, if the course keeps it.
fn taken(e: &Event) -> Option<Taken> {
    let (kind, id) = (e.kind.as_str(), e.target.id.as_str());
    if kind.ends_with("-destroyed-tower") {
        return Some(Taken::Tower);
    }
    if kind.ends_with("-destroyed-fortifier") {
        return Some(Taken::Inhibitor);
    }
    if !(kind.starts_with("player-killed-") && kind.ends_with("TierNPC")) {
        return None;
    }
    match id {
        "baron" => Some(Taken::Baron),
        "elderDragon" => Some(Taken::ElderDragon),
        "riftHerald" => Some(Taken::RiftHerald),
        _ if id.ends_with("Drake") => Some(Taken::Dragon),
        _ if id.ends_with("Atakhan") => Some(Taken::Atakhan),
        _ => None,
    }
}

impl CourseLog {
    /// A series state's clock and gold for this game.
    pub(crate) fn read(&mut self, seconds: f64, envelope: u64, teams: &[TeamGold]) {
        self.clock.set(seconds, envelope);
        let t = self.clock.seconds();
        // A time the clock didn't take says nothing about the gold either.
        if f64::from(t) != seconds.max(0.0).trunc() || self.won.is_some_and(|won| t > won) {
            return;
        }
        self.latest = self.latest.max(t);
        let mut gold = self.gold.unwrap_or_default();
        let mut found = false;
        for team in teams {
            let (Some(id), Some(earned)) = (&team.id, team.earned) else {
                continue;
            };
            let slot = match self.teams.iter().position(|known| known == id) {
                Some(slot) => slot,
                None => {
                    self.teams.push(id.clone());
                    self.teams.len() - 1
                }
            };
            if let Some(g) = gold.get_mut(slot) {
                *g = earned as u32;
                found = true;
            }
        }
        if found {
            // A clock that stepped back adds nothing: those steps are written.
            let before = t.div_ceil(COURSE_STEP_S) as usize;
            while self.steps.len() < before {
                self.steps.push(self.gold.unwrap_or_default());
            }
            self.gold = Some(gold);
        }
    }

    pub(crate) fn apply(&mut self, e: &Event) {
        let t = self.clock.seconds();
        if self.won.is_some_and(|won| t > won) {
            return;
        }
        if e.kind == "team-won-game" {
            self.won = Some(t);
        } else if e.kind.ends_with("-killed-player") {
            self.deaths.push(Died {
                t,
                id: e.target.id.clone(),
                side: state_side(&e.target),
                by: Taker::of(e),
            });
        } else if let Some(what) = taken(e) {
            let by = Taker::of(e);
            self.objectives.push(Took { t, what, by });
        }
    }

    /// The course, once the game's teams and players are known.
    pub(crate) fn finish(
        &self,
        teams: &[(TeamId, String, Side)],
        players: &[Participant],
    ) -> Course {
        let length = self.won.unwrap_or(self.latest);
        let mut deaths: Vec<Death> = self
            .deaths
            .iter()
            .filter_map(|d| {
                let who = players.iter().position(|p| p.player.0 == d.id);
                // The victim's side, or else the one the killer isn't on.
                let side = d
                    .side
                    .or_else(|| who.map(|i| players[i].side))
                    .or_else(|| d.by.side(teams, players).map(Side::opponent))?;
                Some(Death {
                    t: d.t,
                    side,
                    who: who.and_then(|i| u8::try_from(i).ok()),
                })
            })
            .collect();
        deaths.sort_by_key(|d| d.t);
        let mut objectives: Vec<Objective> = self
            .objectives
            .iter()
            .filter_map(|o| {
                Some(Objective {
                    t: o.t,
                    side: o.by.side(teams, players)?,
                    what: o.what,
                })
            })
            .collect();
        objectives.sort_by_key(|o| o.t);
        Course {
            length,
            earned: self.earned(length, teams),
            deaths,
            objectives,
        }
    }

    /// What blue and red earned in each step up to `length`, and one step more for the end.
    fn earned(&self, length: u32, teams: &[(TeamId, String, Side)]) -> Vec<[u16; 2]> {
        let Some(last) = self.gold else {
            return Vec::new();
        };
        let slot = |side: Side| {
            let team = teams.iter().find(|t| t.2 == side)?;
            self.teams.iter().position(|id| *id == team.0 .0)
        };
        let slots = [slot(Side::Blue), slot(Side::Red)];
        let mut steps = self.steps.clone();
        steps.resize(length.div_ceil(COURSE_STEP_S) as usize, last);
        steps.push(last);
        // Tens written so far: rounding the total keeps errors from adding up, and gold
        // that was taken back isn't written a second time.
        let mut written = [0u32; 2];
        steps
            .iter()
            .map(|gold| {
                std::array::from_fn(|side| {
                    let total = slots[side].and_then(|i| gold.get(i)).copied().unwrap_or(0);
                    let more = (total.saturating_add(5) / 10).saturating_sub(written[side]);
                    let more = u16::try_from(more).unwrap_or(u16::MAX);
                    written[side] += u32::from(more);
                    more
                })
            })
            .collect()
    }
}

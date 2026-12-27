//! What one team tends to do (specs/10-opponent-draft.md): its players' champion
//! pools and its bans, counted from its latest games. Pure and never stored: the
//! App builds it from the games it has loaded.

use crate::history::fade;
use crate::model::{role_index, ROLES};
use crate::state::is_skipped_ban;
use core_model::{
    day, ActionKind, ChampionId, DraftAction, GameRecord, Participant, PlayerId, Role, Side, TeamId,
};
use std::collections::BTreeMap;

/// How many of the latest games count, for a player's pool and for a team's bans.
pub const POOL_GAMES: usize = 40;

/// A player's pick, or a ban against the team, counts half as much after this many days:
/// both change more slowly than what is popular.
const HALF_LIFE: f32 = 28.0;
/// Added to these, at the usual rates, so that few games say little.
const PRIOR: f32 = 4.0;

/// One champion in a player's pool.
#[derive(Clone, Debug, PartialEq)]
pub struct PoolEntry {
    pub champion: ChampionId,
    pub picks: u32,
    pub wins: u32,
    /// Picks whose game has a known result.
    pub known_results: u32,
    /// Picks in the player's own role, older ones for less.
    habit: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerPool {
    pub player: PlayerId,
    pub name: String,
    /// Their role in the team's latest game.
    pub role: Option<Role>,
    /// Games counted (at most [`POOL_GAMES`]), for any team.
    pub games: u32,
    /// Most picks first.
    pub champions: Vec<PoolEntry>,
}

impl PlayerPool {
    /// How often the player picks each champion of the sorted `roster`, starting from the
    /// `usual` rates.
    pub(crate) fn shares(&self, roster: &[ChampionId], usual: &[f32]) -> Vec<f32> {
        let all: f32 = self.champions.iter().map(|e| e.habit).sum();
        let mut out: Vec<f32> = usual.iter().map(|u| PRIOR * u).collect();
        for e in &self.champions {
            if let Ok(i) = roster.binary_search(&e.champion) {
                out[i] += e.habit;
            }
        }
        out.iter_mut().for_each(|x| *x /= all + PRIOR);
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TeamProfile {
    pub team: TeamId,
    /// As broadcast in the team's latest game.
    pub name: String,
    games: u32,
    lineup: Vec<PlayerPool>,
    bans: BTreeMap<ChampionId, u32>,
    bans_against: BTreeMap<ChampionId, BannedAgainst>,
    /// [`Self::games`], older ones for less.
    weight: f32,
}

/// What other teams do about a champion of theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BannedAgainst {
    games: u32,
    /// The same, older games for less.
    habit: f32,
}

/// What is known of the two teams of a draft. By side, not by "ours" and "theirs", because
/// the App flips `our_side` to score the other team's turn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Teams<'a> {
    pub blue: Option<&'a TeamProfile>,
    pub red: Option<&'a TeamProfile>,
}

impl<'a> Teams<'a> {
    /// The team on `side`.
    pub fn on(&self, side: Side) -> Option<&'a TeamProfile> {
        match side {
            Side::Blue => self.blue,
            Side::Red => self.red,
        }
    }

    /// `ours` plays on `side`, `theirs` on the other.
    pub fn new(side: Side, ours: Option<&'a TeamProfile>, theirs: Option<&'a TeamProfile>) -> Self {
        match side {
            Side::Blue => Self {
                blue: ours,
                red: theirs,
            },
            Side::Red => Self {
                blue: theirs,
                red: ours,
            },
        }
    }
}

impl TeamProfile {
    /// The profile of `team` from `games`, oldest first. `None` without a valid
    /// game of theirs.
    pub fn build(games: &[&GameRecord], team: &TeamId) -> Option<Self> {
        let newest_first = || games.iter().rev().filter(|g| g.game.valid);
        let theirs: Vec<(&GameRecord, &str, Side)> = newest_first()
            .filter_map(|g| {
                let (_, name, side) = g.teams.iter().find(|(id, _, _)| id == team)?;
                Some((*g, name.as_str(), *side))
            })
            .take(POOL_GAMES)
            .collect();
        let &(latest, name, side) = theirs.first()?;

        let today = games.iter().filter_map(|g| day(&g.date)).max();
        let mut bans: BTreeMap<ChampionId, u32> = BTreeMap::new();
        let mut bans_against: BTreeMap<ChampionId, BannedAgainst> = BTreeMap::new();
        let mut weight = 0.0;
        for (g, _, side) in &theirs {
            let age = today.zip(day(&g.date)).map_or(0, |(now, then)| now - then);
            let fresh = fade(age, HALF_LIFE);
            weight += fresh;
            let banned = |a: &&DraftAction| a.kind == ActionKind::Ban && !is_skipped_ban(a);
            for a in g.draft.actions.iter().filter(banned) {
                if a.side == *side {
                    *bans.entry(a.champion.clone()).or_default() += 1;
                } else {
                    let e = bans_against.entry(a.champion.clone()).or_default();
                    e.games += 1;
                    e.habit += fresh;
                }
            }
        }
        let mut lineup: Vec<PlayerPool> = latest
            .participants
            .iter()
            .filter(|p| p.side == side)
            .map(|p| player_pool(p, today, newest_first().copied()))
            .collect();
        lineup.sort_by_key(|p| p.role.map_or(ROLES.len(), role_index));
        Some(Self {
            team: team.clone(),
            name: name.to_string(),
            games: count(theirs.len()),
            lineup,
            bans,
            bans_against,
            weight,
        })
    }

    /// The players of the team's latest game, in role order, unknown roles last.
    pub fn lineup(&self) -> &[PlayerPool] {
        &self.lineup
    }

    /// The player in `role`.
    pub(crate) fn player(&self, role: Role) -> Option<&PlayerPool> {
        self.lineup.iter().find(|p| p.role == Some(role))
    }

    /// Team games counted for the bans (at most [`POOL_GAMES`]).
    pub fn games(&self) -> u32 {
        self.games
    }

    /// How many champions its players really play: for each player, how often they picked
    /// each of their five favourites, where every further game of one counts for less.
    pub(crate) fn depth(&self) -> f32 {
        let of = |p: &PlayerPool| -> f32 {
            let five = p.champions.iter().take(5);
            five.map(|e| (e.picks as f32).ln_1p()).sum::<f32>() / 5.0
        };
        self.lineup.iter().map(of).sum()
    }

    /// How often the team banned `c` in [`Self::games`].
    pub fn bans(&self, c: &ChampionId) -> u32 {
        self.bans.get(c).copied().unwrap_or(0)
    }

    /// How often other teams banned `c` against them in [`Self::games`].
    pub fn banned_against(&self, c: &ChampionId) -> u32 {
        self.bans_against.get(c).map_or(0, |b| b.games)
    }

    /// How often other teams ban each champion of `roster` against them, starting from
    /// the `usual` rates.
    pub(crate) fn banned_against_shares(&self, roster: &[ChampionId], usual: &[f32]) -> Vec<f32> {
        let habit = |c: &ChampionId| self.bans_against.get(c).map_or(0.0, |b| b.habit);
        let share = |(c, u): (&ChampionId, &f32)| (PRIOR * u + habit(c)) / (PRIOR + self.weight);
        roster.iter().zip(usual).map(share).collect()
    }

    /// Players who still need a champion (their role is in `roles`) and picked `c`,
    /// the one with the most picks first.
    pub fn players_of<'a>(
        &'a self,
        c: &ChampionId,
        roles: &[Role],
    ) -> Vec<(&'a PlayerPool, &'a PoolEntry)> {
        let mut out: Vec<_> = self
            .lineup
            .iter()
            .filter(|p| p.role.is_some_and(|r| roles.contains(&r)))
            .filter_map(|p| Some((p, p.champions.iter().find(|e| &e.champion == c)?)))
            .collect();
        out.sort_by_key(|(_, e)| std::cmp::Reverse(e.picks));
        out
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// `who`'s picks in their latest games, whichever team they played for.
fn player_pool<'a>(
    who: &Participant,
    today: Option<i32>,
    newest_first: impl Iterator<Item = &'a GameRecord>,
) -> PlayerPool {
    let mut pool: BTreeMap<ChampionId, PoolEntry> = BTreeMap::new();
    let mut games = 0;
    let played = newest_first
        .filter_map(|g| {
            let me = g.participants.iter().find(|p| p.player == who.player)?;
            Some((g, me))
        })
        .take(POOL_GAMES);
    for (g, me) in played {
        games += 1;
        let e = pool
            .entry(me.champion.clone())
            .or_insert_with(|| PoolEntry {
                champion: me.champion.clone(),
                picks: 0,
                wins: 0,
                known_results: 0,
                habit: 0.0,
            });
        e.picks += 1;
        e.wins += u32::from(g.winner == Some(me.side));
        e.known_results += u32::from(g.winner.is_some());
        if me.role == who.role {
            let age = today.zip(day(&g.date)).map_or(0, |(now, then)| now - then);
            e.habit += fade(age, HALF_LIFE);
        }
    }
    let mut champions: Vec<PoolEntry> = pool.into_values().collect();
    champions.sort_by(|a, b| {
        b.picks
            .cmp(&a.picks)
            .then_with(|| a.champion.cmp(&b.champion))
    });
    PlayerPool {
        player: who.player.clone(),
        name: who.name.clone(),
        role: who.role,
        games,
        champions,
    }
}

//! What one team tends to do (specs/10-opponent-draft.md): its players' champion
//! pools and its bans, counted from its latest games. Pure and never stored: the
//! App builds it from the games it has loaded.

use crate::model::{role_index, ROLES};
use crate::state::is_skipped_ban;
use core_model::{ActionKind, ChampionId, GameRecord, Participant, PlayerId, Role, Side, TeamId};
use std::collections::BTreeMap;

/// How many of the latest games count, for a player's pool and for a team's bans.
pub const POOL_GAMES: usize = 40;

/// One champion in a player's pool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolEntry {
    pub champion: ChampionId,
    pub picks: u32,
    pub wins: u32,
    /// Picks whose game has a known result.
    pub known_results: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpponentProfile {
    pub team: TeamId,
    /// As broadcast in the team's latest game.
    pub name: String,
    games: u32,
    lineup: Vec<PlayerPool>,
    bans: BTreeMap<ChampionId, u32>,
}

/// A known team on one side of the draft. The side is explicit because the App
/// flips `our_side` to score the other team's turn.
#[derive(Clone, Copy, Debug)]
pub struct Opponent<'a> {
    pub side: Side,
    pub profile: &'a OpponentProfile,
}

/// Added to the games of a rate, so a habit seen in few games weighs less.
const SHRINK: f32 = 10.0;

impl OpponentProfile {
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

        let mut bans: BTreeMap<ChampionId, u32> = BTreeMap::new();
        for (g, _, side) in &theirs {
            for a in &g.draft.actions {
                if a.side == *side && a.kind == ActionKind::Ban && !is_skipped_ban(a) {
                    *bans.entry(a.champion.clone()).or_default() += 1;
                }
            }
        }
        let mut lineup: Vec<PlayerPool> = latest
            .participants
            .iter()
            .filter(|p| p.side == side)
            .map(|p| player_pool(p, newest_first().copied()))
            .collect();
        lineup.sort_by_key(|p| p.role.map_or(ROLES.len(), role_index));
        Some(Self {
            team: team.clone(),
            name: name.to_string(),
            games: count(theirs.len()),
            lineup,
            bans,
        })
    }

    /// The players of the team's latest game, in role order, unknown roles last.
    pub fn lineup(&self) -> &[PlayerPool] {
        &self.lineup
    }

    /// Team games counted for the bans (at most [`POOL_GAMES`]).
    pub fn games(&self) -> u32 {
        self.games
    }

    /// How often the team banned `c` in [`Self::games`].
    pub fn bans(&self, c: &ChampionId) -> u32 {
        self.bans.get(c).copied().unwrap_or(0)
    }

    /// Players who still need a champion (their role is in `roles`) and picked `c`,
    /// the most used to it first.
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
        out.sort_by(|a, b| shrunk(b.1.picks, b.0.games).total_cmp(&shrunk(a.1.picks, a.0.games)));
        out
    }

    /// How much one of the players still to pick plays `c`: the highest
    /// picks / (games + 10).
    pub fn comfort(&self, c: &ChampionId, roles: &[Role]) -> f32 {
        self.players_of(c, roles)
            .first()
            .map_or(0.0, |(p, e)| shrunk(e.picks, p.games))
    }

    /// How often the team bans `c`: bans / (games + 10).
    pub fn ban_rate(&self, c: &ChampionId) -> f32 {
        shrunk(self.bans(c), self.games)
    }
}

fn shrunk(n: u32, games: u32) -> f32 {
    n as f32 / (games as f32 + SHRINK)
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// `who`'s picks in their latest games, whichever team they played for.
fn player_pool<'a>(
    who: &Participant,
    newest_first: impl Iterator<Item = &'a GameRecord>,
) -> PlayerPool {
    let mut pool: BTreeMap<ChampionId, PoolEntry> = BTreeMap::new();
    let mut games = 0;
    let played = newest_first
        .filter_map(|g| {
            let me = g.participants.iter().find(|p| p.player == who.player)?;
            Some((g.winner, me))
        })
        .take(POOL_GAMES);
    for (winner, me) in played {
        games += 1;
        let e = pool
            .entry(me.champion.clone())
            .or_insert_with(|| PoolEntry {
                champion: me.champion.clone(),
                picks: 0,
                wins: 0,
                known_results: 0,
            });
        e.picks += 1;
        e.wins += u32::from(winner == Some(me.side));
        e.known_results += u32::from(winner.is_some());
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

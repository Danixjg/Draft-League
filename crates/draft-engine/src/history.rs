//! What pros have done so far, the latest games most: which champions are picked in each
//! role and banned when they are open, into whom, and next to whom.

use crate::model::{role_index, ROLES};
use crate::state::is_skipped_ban;
use crate::state::{earlier_bans, EarlierBan};
use champions::Champions;
use core_model::{day, ActionKind, ChampionId, GameRecord, Role, Side, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// A game counts half as much after this many days: about one patch.
const HALF_LIFE: f32 = 14.0;
/// Added to the times a champion was open, so one lucky pick isn't a habit.
const PRIOR: f32 = 3.0;
/// How often a champion nobody has taken yet is expected to be.
const RARE: f32 = 0.002;
/// Added to a champion's games into or next to another, at its usual rate.
const PAIR_PRIOR: f32 = 16.0;
/// Added to a share before its logarithm, so that "never" isn't infinitely unlikely.
pub(crate) const FLOOR: f32 = 1e-3;
/// How far one game moves a team's rating, before the surprise is taken into account.
const RATING_STEP: f32 = 0.2;
/// Games behind the plain counts shown as reasons.
pub const RECENT_GAMES: usize = 100;

/// Weight of a game `days` old, when it halves every `half_life` days.
pub(crate) fn fade(days: i32, half_life: f32) -> f32 {
    (-(days.max(0) as f32) / half_life).exp2()
}

/// How often each champion was taken, of the times it was open. Faded.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
struct Rates {
    taken: Vec<f32>,
    open: Vec<f32>,
}

impl Rates {
    fn new(n: usize) -> Self {
        Self {
            taken: vec![0.0; n],
            open: vec![0.0; n],
        }
    }

    fn fade(&mut self, by: f32) {
        for x in self.taken.iter_mut().chain(&mut self.open) {
            *x *= by;
        }
    }

    fn add(&mut self, taken: usize, gone: &[bool]) {
        self.taken[taken] += 1.0;
        for (open, gone) in self.open.iter_mut().zip(gone) {
            *open += f32::from(u8::from(!gone));
        }
    }

    fn shares(&self) -> Vec<f32> {
        self.taken
            .iter()
            .zip(&self.open)
            .map(|(taken, open)| (taken + PRIOR * RARE) / (open + PRIOR))
            .collect()
    }
}

/// For each champion, how many games each other one was played into it, or next to it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
struct Pairs(Vec<BTreeMap<u16, u32>>);

impl Pairs {
    fn new(n: usize) -> Self {
        Self(vec![BTreeMap::new(); n])
    }

    fn add(&mut self, other: usize, champion: usize) {
        *self.0[other].entry(champion as u16).or_default() += 1;
    }

    /// Games of `champion` with `other`, of all games `other` had a partner in.
    fn games(&self, other: usize, champion: usize) -> (u32, u32) {
        let row = &self.0[other];
        let n = row.get(&(champion as u16)).copied().unwrap_or(0);
        (n, row.values().sum())
    }

    /// `ln` of how much more often than usual each champion was played with `other`.
    /// `usual` sums to 1.
    fn lifts(&self, other: usize, usual: &[f32]) -> Vec<f32> {
        let row = &self.0[other];
        let all = row.values().sum::<u32>() as f32;
        usual
            .iter()
            .enumerate()
            .map(|(c, usual)| {
                let n = row.get(&(c as u16)).copied().unwrap_or(0) as f32;
                ((n / usual + PAIR_PRIOR) / (all + PAIR_PRIOR)).ln()
            })
            .collect()
    }
}

/// Plain counts over the whole history.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ChampStats {
    pub picks: u32,
    pub wins: u32,
    /// Picks by role: Top, Jungle, Mid, Bot, Support.
    pub roles: [u32; 5],
}

impl ChampStats {
    pub(crate) fn role_games(&self) -> u32 {
        self.roles.iter().sum()
    }
}

/// One champion taken in a recent game: its place in the roster, and the role it was
/// picked in (`None`: banned).
type Taken = (u16, Option<Role>);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct History {
    /// Every champion that can be suggested (Data Dragon ∪ seen in games), sorted.
    roster: Vec<ChampionId>,
    games: u32,
    /// Day number of the latest game.
    day: Option<i32>,
    picks: [Rates; 5],
    /// The first three bans of each team, and the last two.
    bans: [Rates; 2],
    /// Same role on the other team.
    against: [Pairs; 5],
    /// Support next to each bot champion, and the other way round.
    partners: [Pairs; 2],
    /// For the first, second, … pick of a draft: how often it was each role.
    order: [[u32; 5]; 10],
    stats: Vec<ChampStats>,
    /// How good each team's results are, given whom it played (an Elo rating in log odds).
    ratings: BTreeMap<TeamId, f32>,
    recent: VecDeque<Vec<Taken>>,
}

/// The games of its series that were played before `game`.
fn earlier_games<'a>(
    series: &'a [&GameRecord],
    game: &'a GameRecord,
) -> impl Iterator<Item = &'a GameRecord> {
    series.iter().copied().filter(|e| {
        e.game.valid
            && e.game.session == game.game.session
            && e.game.game_number < game.game.game_number
    })
}

/// What both teams of `game` banned earlier in the series.
pub(crate) fn bans_before(series: &[&GameRecord], game: &GameRecord) -> Vec<EarlierBan> {
    earlier_games(series, game)
        .flat_map(|e| {
            let now = |side: Side| {
                let team = e.teams.iter().find(|(_, _, s)| *s == side);
                let now = game.teams.iter().find(|t| team.is_some_and(|x| x.0 == t.0));
                now.map_or(side, |(_, _, s)| *s)
            };
            earlier_bans(e.game.game_number, &e.draft.actions, now)
        })
        .collect()
}

/// The champions both teams picked earlier in `game`'s series, which hard Fearless locks.
pub(crate) fn fearless_locks(series: &[&GameRecord], game: &GameRecord) -> HashSet<ChampionId> {
    earlier_games(series, game)
        .flat_map(|e| &e.draft.actions)
        .filter(|a| a.kind == ActionKind::Pick)
        .map(|a| a.champion.clone())
        .collect()
}

/// The games of each series together, series in the order they were first played.
pub(crate) fn by_series(games: &[GameRecord]) -> Vec<Vec<&GameRecord>> {
    let mut place: HashMap<&str, usize> = HashMap::new();
    let mut out: Vec<Vec<&GameRecord>> = Vec::new();
    for g in games {
        let i = *place.entry(&g.game.series_id.0).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[i].push(g);
    }
    out
}

/// The role `side` played `champion` in.
pub(crate) fn role_played(g: &GameRecord, side: Side, champion: &ChampionId) -> Option<Role> {
    g.participants
        .iter()
        .find(|p| p.side == side && &p.champion == champion)
        .and_then(|p| p.role)
}

impl History {
    /// Nothing played yet. The roster is every champion of the game and of `games`.
    pub fn new(champions: &Champions, games: &[GameRecord]) -> Self {
        let mut roster: BTreeSet<ChampionId> = champions.all().map(|c| c.id.clone()).collect();
        let actions = games.iter().flat_map(|g| &g.draft.actions);
        roster.extend(
            actions
                .filter(|a| !is_skipped_ban(a))
                .map(|a| a.champion.clone()),
        );
        let n = roster.len();
        Self {
            roster: roster.into_iter().collect(),
            games: 0,
            day: None,
            picks: std::array::from_fn(|_| Rates::new(n)),
            bans: std::array::from_fn(|_| Rates::new(n)),
            against: std::array::from_fn(|_| Pairs::new(n)),
            partners: std::array::from_fn(|_| Pairs::new(n)),
            order: [[1; 5]; 10],
            stats: vec![ChampStats::default(); n],
            ratings: BTreeMap::new(),
            recent: VecDeque::new(),
        }
    }

    /// Count the games of one series. Invalid ones are left out.
    pub(crate) fn add_series(&mut self, series: &[&GameRecord]) {
        for g in series.iter().filter(|g| g.game.valid) {
            self.age_to(day(&g.date));
            self.add(g, &fearless_locks(series, g));
        }
    }

    fn age_to(&mut self, today: Option<i32>) {
        if let (Some(before), Some(today)) = (self.day, today) {
            if today > before {
                let by = fade(today - before, HALF_LIFE);
                for r in self.picks.iter_mut().chain(&mut self.bans) {
                    r.fade(by);
                }
            }
        }
        self.day = self.day.max(today);
    }

    fn add(&mut self, g: &GameRecord, locked: &HashSet<ChampionId>) {
        self.games += 1;
        let mut gone = vec![false; self.roster.len()];
        for i in locked.iter().filter_map(|c| self.place(c)) {
            gone[i] = true;
        }
        let mut taken = Vec::new();
        let mut picked = 0;
        for a in &g.draft.actions {
            // A skipped ban isn't in the roster.
            let Some(c) = self.place(&a.champion) else {
                continue;
            };
            let role = match a.kind {
                ActionKind::Ban => {
                    self.bans[usize::from(picked > 0)].add(c, &gone);
                    None
                }
                ActionKind::Pick => {
                    let role = role_played(g, a.side, &a.champion);
                    if let Some(r) = role.map(role_index) {
                        self.picks[r].add(c, &gone);
                        self.stats[c].roles[r] += 1;
                        if let Some(order) = self.order.get_mut(picked) {
                            order[r] += 1;
                        }
                    }
                    self.stats[c].picks += 1;
                    self.stats[c].wins += u32::from(g.winner == Some(a.side));
                    picked += 1;
                    role
                }
            };
            taken.push((c as u16, role));
            gone[c] = true;
        }
        self.recent.push_back(taken);
        if self.recent.len() > RECENT_GAMES {
            self.recent.pop_front();
        }
        self.add_pairs(g);
        self.rate(g);
    }

    /// The winner takes rating from the loser, more for a win nobody expected.
    fn rate(&mut self, g: &GameRecord) {
        let team = |won: bool| g.teams.iter().find(|t| (Some(t.2) == g.winner) == won);
        let (Some(_), Some((winner, ..)), Some((loser, ..))) = (g.winner, team(true), team(false))
        else {
            return;
        };
        let lead = self.rating(winner) - self.rating(loser);
        let step = RATING_STEP / (1.0 + lead.exp());
        *self.ratings.entry(winner.clone()).or_default() += step;
        *self.ratings.entry(loser.clone()).or_default() -= step;
    }

    /// 0 for a team without results.
    pub(crate) fn rating(&self, team: &TeamId) -> f32 {
        self.ratings.get(team).copied().unwrap_or(0.0)
    }

    fn add_pairs(&mut self, g: &GameRecord) {
        let played = |side: Side, role: Role| {
            let p = g
                .participants
                .iter()
                .find(|p| p.side == side && p.role == Some(role))?;
            self.place(&p.champion)
        };
        let lanes = ROLES.map(|r| (played(Side::Blue, r), played(Side::Red, r)));
        for (pairs, lane) in self.against.iter_mut().zip(lanes) {
            if let (Some(blue), Some(red)) = lane {
                pairs.add(red, blue);
                pairs.add(blue, red);
            }
        }
        let [.., bot, support] = lanes;
        for (bot, support) in [(bot.0, support.0), (bot.1, support.1)] {
            if let (Some(bot), Some(support)) = (bot, support) {
                self.partners[0].add(bot, support);
                self.partners[1].add(support, bot);
            }
        }
    }

    pub fn roster(&self) -> &[ChampionId] {
        &self.roster
    }

    /// `c`'s place in the roster.
    pub(crate) fn place(&self, c: &ChampionId) -> Option<usize> {
        self.roster.binary_search(c).ok()
    }

    pub fn games(&self) -> u32 {
        self.games
    }

    /// Day number of the latest game, from which the others fade.
    pub(crate) fn day(&self) -> Option<i32> {
        self.day
    }

    pub(crate) fn stats(&self, c: usize) -> &ChampStats {
        &self.stats[c]
    }

    /// How often each champion is picked in `role` when it's open.
    pub(crate) fn pick_shares(&self, role: Role) -> Vec<f32> {
        self.picks[role_index(role)].shares()
    }

    /// Each champion's share of all games in `role`, however old, with `extra` games for
    /// each. Matchups are counted over the same games, so this is what is usual for them.
    pub(crate) fn career_shares(&self, role: Role, extra: f32) -> Vec<f32> {
        let games = |s: &ChampStats| s.roles[role_index(role)] as f32 + extra;
        let all: f32 = self.stats.iter().map(games).sum();
        self.stats.iter().map(|s| games(s) / all).collect()
    }

    /// How often each champion is banned when it's open, among a team's first three bans
    /// or its `last` two.
    pub(crate) fn ban_shares(&self, last: bool) -> Vec<f32> {
        self.bans[usize::from(last)].shares()
    }

    pub(crate) fn against(&self, role: Role) -> Beside<'_> {
        Beside(&self.against[role_index(role)])
    }

    /// Games of bot and support champions with their partner; `None` for other roles.
    pub(crate) fn partner(&self, role: Role) -> Option<(Role, Beside<'_>)> {
        match role {
            Role::Support => Some((Role::Bot, Beside(&self.partners[0]))),
            Role::Bot => Some((Role::Support, Beside(&self.partners[1]))),
            _ => None,
        }
    }

    /// How likely the `n`th pick of a draft (0–9) is for each of the `open` roles.
    pub(crate) fn role_odds(&self, n: usize, open: &[Role]) -> Vec<f32> {
        let order = &self.order[n.min(self.order.len() - 1)];
        let count = |r: &Role| order[role_index(*r)] as f32;
        let all: f32 = open.iter().map(count).sum();
        open.iter().map(|r| count(r) / all).collect()
    }

    /// The latest games counted by [`Self::recent`].
    pub(crate) fn recent_games(&self) -> u32 {
        self.recent.len() as u32
    }

    /// In how many of the latest games each champion was taken in a way that `counts`.
    pub(crate) fn recent(&self, counts: impl Fn(Option<Role>) -> bool) -> Vec<u32> {
        let mut out = vec![0; self.roster.len()];
        for (c, how) in self.recent.iter().flatten() {
            out[usize::from(*c)] += u32::from(counts(*how));
        }
        out
    }
}

/// Games of champions into, or next to, another one.
#[derive(Clone, Copy)]
pub(crate) struct Beside<'a>(&'a Pairs);

impl Beside<'_> {
    pub(crate) fn games(&self, other: usize, champion: usize) -> (u32, u32) {
        self.0.games(other, champion)
    }

    pub(crate) fn lifts(&self, other: usize, usual: &[f32]) -> Vec<f32> {
        self.0.lifts(other, usual)
    }
}

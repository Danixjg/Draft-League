//! Suggestions. A pick is likely when the champion is picked a lot lately, its player
//! plays it, it goes well with the lane partner, and it answers the lane opponent. How
//! much each reason counts is learned from past drafts ([`crate::fit`]).

use crate::history::{Beside, ChampStats, History, FLOOR};
use crate::logit::{odds, value};
use crate::state::{DraftState, EarlierBan};
use crate::team::{TeamProfile, Teams};
use champions::Champions;
use core_model::{ActionKind, ChampionId, GameRecord, Role, Side};
use serde::{Deserialize, Serialize};

pub const ROLES: [Role; 5] = [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support];

/// A champion is played in a role from this share of its games.
const FLEX_SHARE: f32 = 0.2;
/// A matchup is shown as a reason from this many games, and this many times the usual rate.
const MIN_PAIR_GAMES: u32 = 5;
const MIN_PAIR_LIFT: f32 = 1.25;

pub(crate) fn role_index(r: Role) -> usize {
    match r {
        Role::Top => 0,
        Role::Jungle => 1,
        Role::Mid => 2,
        Role::Bot => 3,
        Role::Support => 4,
    }
}

/// What a number in a suggestion means.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EvidenceKind {
    /// Value = the latest games it was picked or banned in, sample = the latest games.
    Presence,
    /// Value = games won, sample = picks.
    Wins,
    /// Share of its games in this role. The first is the role it is suggested for, any
    /// others have a share of at least 0.2. Sample = games with a known role.
    RoleShare(Role),
    /// It was picked into the given champion, in the same role, in `games` games. Value =
    /// how many times the usual rate that is, sample = all games of the given champion.
    Into { champion: ChampionId, games: u32 },
    /// The same for the bot champion next to a support, or the other way round.
    With { champion: ChampionId, games: u32 },
    /// A player of a known team picks it: of the picking one, or of the one that is banned
    /// against. Value = picks, sample = their games.
    PickedBy {
        player: String,
        wins: u32,
        known_results: u32,
    },
    /// The banning team bans it. Value = bans, sample = its games.
    BannedByTeam,
    /// Others ban it against the other team. Value = bans, sample = that team's games.
    BannedAgainst,
    /// The banning team banned it earlier in the series, last in `game`. Value = in how
    /// many games, sample = the games played.
    BannedThisSeries { game: u8 },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Evidence {
    pub kind: EvidenceKind,
    pub value: f32,
    pub sample: u32,
}

impl Evidence {
    pub fn new(kind: EvidenceKind, value: f32, sample: u32) -> Self {
        Evidence {
            kind,
            value,
            sample,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub champion: ChampionId,
    /// How likely the model finds it that a pro team takes this champion now, 0–1.
    pub score: f32,
    pub evidence: Vec<Evidence>,
}

/// Reasons for a pick in a role: how often it's picked there lately, how often the player
/// picks it, the lane opponent's champion, the lane partner's champion.
pub(crate) type PickReasons = [f32; 4];
/// Reasons for a ban: how often it's banned lately, how often the other team's open roles
/// pick it, and its players in them, how often others ban it against that team, and
/// whether the banning team banned it earlier in the series, with its first three bans or
/// with its last two (0 or 1).
pub(crate) type BanReasons = [f32; 6];

/// How much each reason counts. All reasons but the last two are logarithms, so weights
/// are exponents.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    /// For a team's first three picks, and its last two.
    pub pick: [PickReasons; 2],
    /// For a team's first three bans, and its last two.
    pub ban: [BanReasons; 2],
    /// For a pick in a later game: see [`crate::later::Habits`].
    pub next: [f32; 2],
    /// For winning a game: better results, and from game 2 a deeper champion pool.
    pub win: [f32; 2],
    /// For winning a game under way: the gold lead, and the lead × time.
    pub course: [f32; 2],
}

/// Everything counts, the latest games most. For a model that wasn't fitted.
impl Default for Weights {
    fn default() -> Self {
        Weights {
            pick: [[1.0, 0.5, 0.5, 0.5]; 2],
            ban: [
                [0.5, 0.0, 0.5, 0.5, 1.0, 0.5],
                [0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
            ],
            next: [0.5, 0.5],
            win: [1.0, 0.0],
            course: [2.0, 2.0],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DraftModel {
    pub weights: Weights,
    history: History,
}

impl DraftModel {
    /// Knows every valid one of `games`, which are in playing order.
    pub fn train(games: &[GameRecord], champions: &Champions) -> Self {
        let mut model = Self::new(History::new(champions, games));
        for series in crate::history::by_series(games) {
            model.learn(&series);
        }
        model
    }

    pub(crate) fn new(history: History) -> Self {
        Self {
            weights: Weights::default(),
            history,
        }
    }

    /// Count one more series, the latest so far.
    pub(crate) fn learn(&mut self, series: &[&GameRecord]) {
        self.history.add_series(series);
    }

    pub fn with_weights(mut self, weights: Weights) -> Self {
        self.weights = weights;
        self
    }

    pub(crate) fn history(&self) -> &History {
        &self.history
    }

    /// Number of games it knows.
    pub fn games(&self) -> u32 {
        self.history.games()
    }

    /// Day number of the latest game it knows (see [`core_model::day`]). Older games count
    /// for less from that day on, not from today.
    pub fn latest_game(&self) -> Option<i32> {
        self.history.day()
    }

    /// Every champion it can suggest.
    pub fn candidates(&self) -> &[ChampionId] {
        self.history.roster()
    }

    pub fn stats(&self, c: &ChampionId) -> Option<&ChampStats> {
        Some(self.history.stats(self.history.place(c)?))
    }

    pub fn role_share(&self, c: &ChampionId, r: Role) -> f32 {
        match self.stats(c) {
            Some(s) if s.role_games() > 0 => s.roles[role_index(r)] as f32 / s.role_games() as f32,
            _ => 0.0,
        }
    }

    /// Roles `side` still has to fill, with its picks in their most likely roles.
    pub fn open_roles(&self, s: &DraftState, side: Side) -> Vec<Role> {
        let filled = self.assign_roles(&s.picks(side));
        ROLES.into_iter().filter(|r| !filled.contains(r)).collect()
    }

    /// Best role assignment of picked champions (max Σ role share), brute force.
    pub fn assign_roles(&self, picks: &[&ChampionId]) -> Vec<Role> {
        fn go(
            m: &DraftModel,
            picks: &[&ChampionId],
            used: &mut Vec<Role>,
            best: &mut (f32, Vec<Role>),
            acc: f32,
        ) {
            let Some((first, rest)) = picks.split_first() else {
                if acc > best.0 || best.1.is_empty() {
                    *best = (acc, used.clone());
                }
                return;
            };
            for r in ROLES {
                if used.contains(&r) {
                    continue;
                }
                used.push(r);
                go(m, rest, used, best, acc + m.role_share(first, r));
                used.pop();
            }
        }
        let picks = &picks[..picks.len().min(5)];
        if picks.is_empty() {
            return Vec::new();
        }
        let mut best = (f32::MIN, Vec::new());
        go(self, picks, &mut Vec::new(), &mut best, 0.0);
        best.1
    }

    /// The champion `side` has in `role`, as a place in the roster.
    fn holder(&self, s: &DraftState, side: Side, role: Role) -> Option<usize> {
        let picks = s.picks(side);
        let roles = self.assign_roles(&picks);
        let i = roles.iter().position(|r| *r == role)?;
        self.history.place(picks.get(i)?)
    }

    /// What speaks for each champion as `side`'s pick in `role`.
    pub(crate) fn pick_reasons(
        &self,
        s: &DraftState,
        side: Side,
        profile: Option<&TeamProfile>,
        role: Role,
    ) -> Vec<PickReasons> {
        let habits = self.habits(profile, role);
        // Half a game each, so that none is impossible.
        let usual = self.history.career_shares(role, 0.5);
        let none = || vec![0.0; habits.len()];
        let into = self
            .holder(s, side.opponent(), role)
            .map_or_else(none, |x| self.history.against(role).lifts(x, &usual));
        let with = self
            .history
            .partner(role)
            .and_then(|(partner, pairs)| Some(pairs.lifts(self.holder(s, side, partner)?, &usual)))
            .unwrap_or_else(none);
        habits
            .iter()
            .enumerate()
            .map(|(i, [everybody, player])| [*everybody, *player, into[i], with[i]])
            .collect()
    }

    /// How often the player in `role` picks each champion, starting from how often
    /// everybody does (`shares`), which is all we have for an unknown player.
    pub(crate) fn player_shares(
        &self,
        profile: Option<&TeamProfile>,
        role: Role,
        shares: &[f32],
    ) -> Vec<f32> {
        let all: f32 = shares.iter().sum();
        let usual: Vec<f32> = shares.iter().map(|x| x / all).collect();
        match profile.and_then(|p| p.player(role)) {
            Some(player) => player.shares(self.history.roster(), &usual),
            None => usual,
        }
    }

    /// What speaks for each champion as our side's ban, against a team that still has to
    /// fill `open`.
    pub(crate) fn ban_reasons(
        &self,
        s: &DraftState,
        profile: Option<&TeamProfile>,
        open: &[Role],
    ) -> Vec<BanReasons> {
        let banned = self.history.ban_shares(is_last_bans(s));
        let against = self.banned_against_shares(profile);
        let mut again = vec![[0.0; 2]; banned.len()];
        for ban in s.earlier_bans.iter().filter(|b| b.side == s.our_side) {
            if let Some(i) = self.history.place(&ban.champion) {
                again[i][usize::from(ban.late)] = 1.0;
            }
        }
        let mut picked = vec![0.0; banned.len()];
        let mut theirs = vec![0.0; banned.len()];
        for role in open {
            let shares = self.history.pick_shares(*role);
            let player = self.player_shares(profile, *role, &shares);
            for i in 0..banned.len() {
                picked[i] += shares[i];
                theirs[i] += player[i];
            }
        }
        (0..banned.len())
            .map(|i| {
                let shares = [banned[i], picked[i], theirs[i], against[i]];
                let [banned, picked, theirs, against] = shares.map(|x| (x + FLOOR).ln());
                let [early, late] = again[i];
                [banned, picked, theirs, against, early, late]
            })
            .collect()
    }

    /// How often others ban each champion against a team, starting from how often it is
    /// banned at all, which is all we have for an unknown team.
    fn banned_against_shares(&self, profile: Option<&TeamProfile>) -> Vec<f32> {
        let [first, last] = [false, true].map(|last| self.history.ban_shares(last));
        let usual: Vec<f32> = first.iter().zip(&last).map(|(a, b)| a + b).collect();
        match profile {
            Some(p) => p.banned_against_shares(self.history.roster(), &usual),
            None => usual,
        }
    }

    /// Places in the roster that can still be taken.
    pub(crate) fn available(&self, s: &DraftState) -> Vec<usize> {
        let roster = self.history.roster();
        (0..roster.len())
            .filter(|&i| !s.is_unavailable(&roster[i]))
            .collect()
    }

    /// The most likely champions of `from`, by their reasons.
    fn odds_of<const K: usize>(
        &self,
        from: &[usize],
        weights: &[f32; K],
        reasons: &[[f32; K]],
    ) -> Vec<f32> {
        let values: Vec<f32> = from.iter().map(|&i| value(weights, &reasons[i])).collect();
        odds(&values)
    }

    /// Every champion our side can still ban with its odds, the most likely first (ties in
    /// roster order). See [`Self::suggest_bans_knowing`].
    pub fn ban_odds(&self, s: &DraftState, teams: Teams<'_>) -> Vec<(&ChampionId, f32)> {
        let target = s.our_side.opponent();
        let profile = teams.on(target);
        let from = self.available(s);
        let weights = &self.weights.ban[usize::from(is_last_bans(s))];
        let reasons = self.ban_reasons(s, profile, &self.open_roles(s, target));
        let odds = self.odds_of(&from, weights, &reasons);
        self.best_first(&from, &odds)
    }

    /// Every champion our side can still pick in `role`, or in any open one, as
    /// [`Self::ban_odds`]. See [`Self::suggest_picks_knowing`].
    pub fn pick_odds(
        &self,
        s: &DraftState,
        teams: Teams<'_>,
        role: Option<Role>,
    ) -> Vec<(&ChampionId, f32)> {
        let side = s.our_side;
        let profile = teams.on(side);
        let open = role.map_or_else(|| self.open_roles(s, side), |r| vec![r]);
        let mut from = self.available(s);
        if let Some(r) = role {
            from.retain(|&i| self.role_share(&self.history.roster()[i], r) > 0.0);
        }
        let picked = s.actions.iter().filter(|a| a.kind == ActionKind::Pick);
        let role_odds = self.history.role_odds(picked.count(), &open);
        let weights = &self.weights.pick[usize::from(is_last_picks(s))];
        let mut odds = vec![0.0; from.len()];
        for (role, p) in open.iter().zip(role_odds) {
            let reasons = self.pick_reasons(s, side, profile, *role);
            let in_role = self.odds_of(&from, weights, &reasons);
            for (all, x) in odds.iter_mut().zip(in_role) {
                *all += p * x;
            }
        }
        self.best_first(&from, &odds)
    }

    fn best_first(&self, from: &[usize], odds: &[f32]) -> Vec<(&ChampionId, f32)> {
        let mut v: Vec<(usize, f32)> = from.iter().copied().zip(odds.iter().copied()).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let named = |(i, odds): (usize, f32)| (&self.history.roster()[i], odds);
        v.into_iter().map(named).collect()
    }

    /// Bans for our side: what the other team is likely to want.
    pub fn suggest_bans(&self, s: &DraftState, n: usize) -> Vec<Suggestion> {
        self.suggest_bans_knowing(s, Teams::default(), n)
    }

    /// [`Self::suggest_bans`] with known teams. What the other team's players pick counts,
    /// and what others ban against it. What the banning team usually bans is shown but, on
    /// past drafts, didn't help to predict it.
    pub fn suggest_bans_knowing(
        &self,
        s: &DraftState,
        teams: Teams<'_>,
        n: usize,
    ) -> Vec<Suggestion> {
        let target = s.our_side.opponent();
        let open = self.open_roles(s, target);
        let profile = teams.on(target);
        let banning = teams.on(s.our_side);
        self.with_reasons(self.ban_odds(s, teams), n, |c| {
            let mut evidence = self.evidence(c, &open, profile, None);
            if let Some(p) = banning.filter(|p| p.bans(c) > 0) {
                let bans = p.bans(c) as f32;
                let kind = EvidenceKind::BannedByTeam;
                evidence.insert(0, Evidence::new(kind, bans, p.games()));
            }
            if let Some(p) = profile.filter(|p| p.banned_against(c) > 0) {
                let bans = p.banned_against(c) as f32;
                evidence.push(Evidence::new(EvidenceKind::BannedAgainst, bans, p.games()));
            }
            evidence.extend(banned_this_series(c, s));
            evidence
        })
    }

    /// Picks for our side: any role still open, or only champions played in `role`.
    pub fn suggest_picks(&self, s: &DraftState, role: Option<Role>, n: usize) -> Vec<Suggestion> {
        self.suggest_picks_knowing(s, Teams::default(), role, n)
    }

    /// [`Self::suggest_picks`] with known teams: the champions of our players count.
    pub fn suggest_picks_knowing(
        &self,
        s: &DraftState,
        teams: Teams<'_>,
        role: Option<Role>,
        n: usize,
    ) -> Vec<Suggestion> {
        let side = s.our_side;
        let profile = teams.on(side);
        let open = role.map_or_else(|| self.open_roles(s, side), |r| vec![r]);
        self.with_reasons(self.pick_odds(s, teams, role), n, |c| {
            self.evidence(c, &open, profile, Some(s))
        })
    }

    /// The first `n` of a ranking as suggestions.
    fn with_reasons(
        &self,
        odds: Vec<(&ChampionId, f32)>,
        n: usize,
        reasons: impl Fn(&ChampionId) -> Vec<Evidence>,
    ) -> Vec<Suggestion> {
        odds.into_iter()
            .take(n)
            .map(|(c, score)| Suggestion {
                champion: c.clone(),
                score,
                evidence: reasons(c),
            })
            .collect()
    }

    /// The reasons for a champion in one of `roles`, the team's own habits first: they say
    /// more than what everybody does. `draft`: our picks and theirs, when it's for a pick.
    fn evidence(
        &self,
        c: &ChampionId,
        roles: &[Role],
        profile: Option<&TeamProfile>,
        draft: Option<&DraftState>,
    ) -> Vec<Evidence> {
        let Some(i) = self.history.place(c) else {
            return Vec::new();
        };
        let mut out: Vec<Evidence> = profile
            .map_or_else(Vec::new, |p| p.players_of(c, roles))
            .into_iter()
            .map(|(player, pick)| {
                let kind = EvidenceKind::PickedBy {
                    player: player.name.clone(),
                    wins: pick.wins,
                    known_results: pick.known_results,
                };
                Evidence::new(kind, pick.picks as f32, player.games)
            })
            .collect();
        let role = roles
            .iter()
            .copied()
            .max_by(|a, b| self.role_share(c, *a).total_cmp(&self.role_share(c, *b)));
        if let (Some(s), Some(role)) = (draft, role) {
            out.extend(self.pair_evidence(i, role, s));
        }
        let taken = self.history.recent(|_| true)[i];
        let recent = self.history.recent_games();
        out.push(Evidence::new(EvidenceKind::Presence, taken as f32, recent));
        let stats = self.history.stats(i);
        let wins = stats.wins as f32;
        out.push(Evidence::new(EvidenceKind::Wins, wins, stats.picks));
        let games = stats.role_games();
        if games > 0 {
            let played = |r: &Role| self.role_share(c, *r) >= FLEX_SHARE;
            let others = ROLES.into_iter().filter(|r| Some(*r) != role && played(r));
            out.extend(role.into_iter().chain(others).map(|r| {
                let share = self.role_share(c, r);
                Evidence::new(EvidenceKind::RoleShare(r), share, games)
            }));
        }
        out
    }

    /// The lane opponent and the lane partner, when `i` was played into or next to them
    /// more than usual.
    fn pair_evidence(&self, i: usize, role: Role, s: &DraftState) -> Vec<Evidence> {
        let side = s.our_side;
        let usual = self.history.career_shares(role, 0.0)[i];
        let roster = self.history.roster();
        let mut out = Vec::new();
        let mut add = |x: usize, pairs: Beside<'_>, kind: fn(ChampionId, u32) -> EvidenceKind| {
            let (games, of) = pairs.games(x, i);
            let lift = games as f32 / (usual * of as f32);
            if games >= MIN_PAIR_GAMES && lift >= MIN_PAIR_LIFT {
                out.push(Evidence::new(kind(roster[x].clone(), games), lift, of));
            }
        };
        if let Some(x) = self.holder(s, side.opponent(), role) {
            let into = |champion, games| EvidenceKind::Into { champion, games };
            add(x, self.history.against(role), into);
        }
        if let Some((partner, pairs)) = self.history.partner(role) {
            if let Some(x) = self.holder(s, side, partner) {
                add(x, pairs, |champion, games| EvidenceKind::With {
                    champion,
                    games,
                });
            }
        }
        out
    }
}

/// Whether our side banned `c` earlier in the series.
fn banned_this_series(c: &ChampionId, s: &DraftState) -> Option<Evidence> {
    let ours = |b: &&EarlierBan| b.side == s.our_side && b.champion == *c;
    let times = s.earlier_bans.iter().filter(ours).count();
    let game = s.earlier_bans.iter().filter(ours).map(|b| b.game).max()?;
    let played = s.earlier_bans.iter().map(|b| b.game).max()?;
    let kind = EvidenceKind::BannedThisSeries { game };
    Some(Evidence::new(kind, times as f32, played.into()))
}

/// Whether the next pick is one of the last two of a team, after the second bans.
pub(crate) fn is_last_picks(s: &DraftState) -> bool {
    let picked = s.actions.iter().filter(|a| a.kind == ActionKind::Pick);
    picked.count() >= 6
}

/// Whether the next ban is one of the last two of a team, after the first picks.
pub(crate) fn is_last_bans(s: &DraftState) -> bool {
    s.actions.iter().any(|a| a.kind == ActionKind::Pick)
}

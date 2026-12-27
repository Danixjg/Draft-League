//! How good the suggestions are: replays past drafts, each with a model that knows only
//! the games of earlier series, as the app would have on that day.

use crate::history::{bans_before, by_series, fearless_locks, role_played, History};
use crate::later::NextGames;
use crate::model::{DraftModel, Weights};
use crate::series::Series;
use crate::state::{is_skipped_ban, DraftState};
use crate::team::{TeamProfile, Teams, POOL_GAMES};
use champions::Champions;
use core_model::split::is_test;
use core_model::{
    day, ActionKind, ChampionId, DraftAction, GameRecord, Role, SeriesId, Side, TeamId,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct HitRate {
    pub hits: u32,
    pub total: u32,
}

impl HitRate {
    pub fn rate(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.hits as f32 / self.total as f32
        }
    }

    fn add(&mut self, hit: bool) {
        self.total += 1;
        self.hits += u32::from(hit);
    }
}

/// How often the real choice was in the top of each list, for the same decisions.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Compared {
    /// Ours, knowing both teams.
    pub model: HitRate,
    /// Ours, for a team it doesn't know.
    pub unknown_team: HitRate,
    /// The champions taken that way in the most of the latest 100 games.
    pub popular: HitRate,
    /// The champions the players it is about picked most in their latest 40 games, then
    /// the popular ones. What a coach gets from match histories alone.
    pub most_played: HitRate,
}

impl Compared {
    /// Better than both lists anyone could make.
    pub fn beats_simple_lists(&self) -> bool {
        self.model.rate() > self.popular.rate() && self.model.rate() > self.most_played.rate()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Scores {
    pub games: u32,
    pub bans: Compared,
    /// Picks when the role is known, as when the coach chooses one.
    pub picks_in_role: Compared,
    /// Picks when it could be any role still open.
    pub picks: Compared,
}

/// One real decision, and what was known when it was made.
pub(crate) struct Decision<'a> {
    pub model: &'a DraftModel,
    pub game: &'a GameRecord,
    /// The draft so far, seen from the deciding side.
    pub draft: &'a DraftState,
    pub taken: &'a DraftAction,
    /// The role of a pick, from the game that followed.
    pub role: Option<Role>,
    pub teams: Teams<'a>,
    /// The team the decision is about: the deciding one for a pick, the other for a ban.
    pub about: Option<&'a TeamProfile>,
}

/// One series, and what was known before it.
pub(crate) struct Before<'a> {
    pub model: &'a DraftModel,
    known: &'a [&'a GameRecord],
    pub series: &'a [&'a GameRecord],
}

impl Before<'_> {
    pub fn valid(&self) -> impl Iterator<Item = &GameRecord> {
        self.series.iter().copied().filter(|g| g.game.valid)
    }

    /// The team on `side` of `game`.
    fn profile(&self, game: &GameRecord, side: Side) -> Option<TeamProfile> {
        let (team, _, _) = game.teams.iter().find(|(_, _, s)| *s == side)?;
        TeamProfile::build(self.known, team)
    }

    pub fn profiles(&self, game: &GameRecord) -> [Option<TeamProfile>; 2] {
        [Side::Blue, Side::Red].map(|side| self.profile(game, side))
    }
}

/// Which decisions to replay, and how.
pub(crate) struct Replay<'a> {
    pub champions: &'a Champions,
    pub weights: Weights,
    /// Games the model knows only after this many days, as with match data that old.
    pub days_behind: i32,
    /// Leave out drafts from before the model knew this many games.
    pub min_games: u32,
}

impl Replay<'_> {
    /// Hands every ban and pick of the series that `wanted` selects to `f`. `games` are in
    /// playing order.
    pub fn run(
        &self,
        games: &[GameRecord],
        wanted: impl Fn(&SeriesId) -> bool,
        mut f: impl FnMut(&Decision<'_>),
    ) {
        self.each_series(games, wanted, |before| {
            before.valid().for_each(|g| replay_game(before, g, &mut f));
        });
    }

    /// Hands every series that `wanted` selects to `f`.
    pub fn each_series(
        &self,
        games: &[GameRecord],
        wanted: impl Fn(&SeriesId) -> bool,
        mut f: impl FnMut(&Before<'_>),
    ) {
        let mut model =
            DraftModel::new(History::new(self.champions, games)).with_weights(self.weights);
        let mut known: Vec<&GameRecord> = Vec::new();
        let mut waiting: VecDeque<Vec<&GameRecord>> = VecDeque::new();
        for series in by_series(games) {
            let Some(first) = series.first() else {
                continue;
            };
            let today = day(&first.date);
            while let Some(earlier) = waiting.front() {
                let age = today
                    .zip(day(&earlier[0].date))
                    .map(|(now, then)| now - then);
                if age.is_some_and(|days| days < self.days_behind) {
                    break;
                }
                model.learn(earlier);
                known.extend(earlier);
                waiting.pop_front();
            }
            if wanted(&first.game.series_id) && model.games() >= self.min_games {
                f(&Before {
                    model: &model,
                    known: &known,
                    series: &series,
                });
            }
            waiting.push_back(series);
        }
    }
}

fn replay_game(before: &Before<'_>, game: &GameRecord, f: &mut impl FnMut(&Decision<'_>)) {
    let (model, series) = (before.model, before.series);
    let profiles = before.profiles(game);
    let [blue, red] = profiles.each_ref().map(Option::as_ref);
    let teams = Teams { blue, red };
    let mut draft = DraftState::new(Side::Blue);
    draft.locked = fearless_locks(series, game);
    draft.earlier_bans = bans_before(series, game);
    for taken in &game.draft.actions {
        if !is_skipped_ban(taken) {
            draft.our_side = taken.side;
            let about = match taken.kind {
                ActionKind::Ban => taken.side.opponent(),
                ActionKind::Pick => taken.side,
            };
            f(&Decision {
                model,
                game,
                draft: &draft,
                taken,
                role: role_played(game, taken.side, &taken.champion),
                teams,
                about: teams.on(about),
            });
        }
        // Real drafts are already legal; keep going even if a feed has a duplicate.
        draft.actions.push(taken.clone());
    }
}

impl Decision<'_> {
    /// Checks the real choice against the top `k` of every list.
    fn score(&self, k: usize, scores: &mut Scores) {
        let (model, s) = (self.model, self.draft);
        let hit = |odds: Vec<(&ChampionId, f32)>| -> bool {
            let mut top = odds.iter().take(k);
            top.any(|(c, _)| **c == self.taken.champion)
        };
        if self.taken.kind == ActionKind::Ban {
            let c = &mut scores.bans;
            c.model.add(hit(model.ban_odds(s, self.teams)));
            c.unknown_team.add(hit(model.ban_odds(s, Teams::default())));
            let open = model.open_roles(s, s.our_side.opponent());
            let (popular, most_played) = self.simple_lists(k, &open, |how| how.is_none());
            c.popular.add(popular);
            c.most_played.add(most_played);
            return;
        }
        let picks = |role: Option<Role>, c: &mut Compared| {
            c.model.add(hit(model.pick_odds(s, self.teams, role)));
            c.unknown_team
                .add(hit(model.pick_odds(s, Teams::default(), role)));
            let open = role.map_or_else(|| model.open_roles(s, s.our_side), |r| vec![r]);
            let counts = |how: Option<Role>| how.is_some_and(|r| open.contains(&r));
            let (popular, most_played) = self.simple_lists(k, &open, counts);
            c.popular.add(popular);
            c.most_played.add(most_played);
        };
        picks(None, &mut scores.picks);
        if self.role.is_some() {
            picks(self.role, &mut scores.picks_in_role);
        }
    }

    /// Whether the two lists that need no model have the real choice: see [`simple_lists`].
    fn simple_lists(
        &self,
        k: usize,
        roles: &[Role],
        counts: impl Fn(Option<Role>) -> bool,
    ) -> (bool, bool) {
        let open = self.model.available(self.draft);
        let taken = &self.taken.champion;
        simple_lists(self.model, self.about, open, taken, k, roles, counts)
    }
}

/// Whether `taken` is in the top `k` of the popular and of the most played champions of
/// `open`: `counts` says which way of being taken counts as popular, `roles` whose picks
/// count.
fn simple_lists(
    model: &DraftModel,
    about: Option<&TeamProfile>,
    mut open: Vec<usize>,
    taken: &ChampionId,
    k: usize,
    roles: &[Role],
    counts: impl Fn(Option<Role>) -> bool,
) -> (bool, bool) {
    let history = model.history();
    let popular = history.recent(counts);
    let picks = |id: &ChampionId| -> u32 {
        let players = about.map(|t| t.players_of(id, roles));
        players.iter().flatten().map(|(_, e)| e.picks).sum()
    };
    let mut top = |by: &dyn Fn(usize) -> (u32, u32)| {
        open.sort_by_key(|&i| (std::cmp::Reverse(by(i)), i));
        let mut top = open.iter().take(k);
        top.any(|&i| history.roster()[i] == *taken)
    };
    let picked: Vec<u32> = history.roster().iter().map(picks).collect();
    (top(&|i| (popular[i], 0)), top(&|i| (picked[i], popular[i])))
}

impl Before<'_> {
    /// Checks each player's champion in every game of the series against the forecasts
    /// made before it and before each earlier game.
    fn score_next_games(&self, k: usize, scores: &mut [Compared; 4]) {
        let games: Vec<&GameRecord> = self.valid().collect();
        for (from, now) in games.iter().enumerate() {
            let [blue, red] = self.profiles(now);
            let teams = Teams {
                blue: blue.as_ref(),
                red: red.as_ref(),
            };
            let mut s = DraftState::new(Side::Blue);
            s.locked = fearless_locks(self.series, now);
            let ours = self.model.next_games(&s, teams);
            let unknown = self.model.next_games(&s, Teams::default());
            let open = self.model.available(&s);
            for (ahead, game) in (0u8..).zip(&games[from..]) {
                let c = &mut scores[usize::from(ahead).min(3)];
                for (team, _, side) in &now.teams {
                    let then = game.teams.iter().find(|(id, _, _)| id == team);
                    let picks = game
                        .participants
                        .iter()
                        .filter(|p| then.is_some_and(|t| t.2 == p.side));
                    for p in picks {
                        let Some(role) = p.role else { continue };
                        let hit = |of: &NextGames<'_>| {
                            let odds = of.odds(*side, role, ahead);
                            odds.iter().take(k).any(|(c, _)| **c == p.champion)
                        };
                        c.model.add(hit(&ours));
                        c.unknown_team.add(hit(&unknown));
                        let counts = |how: Option<Role>| how == Some(role);
                        let about = teams.on(*side);
                        let (popular, most_played) = simple_lists(
                            self.model,
                            about,
                            open.clone(),
                            &p.champion,
                            k,
                            &[role],
                            counts,
                        );
                        c.popular.add(popular);
                        c.most_played.add(most_played);
                    }
                }
            }
        }
    }

    /// Checks who won a best of 3 or 5 against who was expected to.
    fn score_series(&self, scores: &mut SeriesScores) {
        let games: Vec<&GameRecord> = self.valid().collect();
        let Some(first) = games.first() else { return };
        let [a, b] = first.teams.each_ref().map(|(team, _, _)| {
            let won = |g: &&&GameRecord| {
                let side = g.teams.iter().find(|(id, _, _)| id == team).map(|t| t.2);
                g.winner.is_some() && g.winner == side
            };
            (team, games.iter().filter(won).count())
        });
        let best_of = match a.1.max(b.1) {
            2 => 3,
            3 => 5,
            _ => return,
        };
        let profile = |team| TeamProfile::build(self.known, team);
        let (Some(us), Some(them)) = (profile(a.0), profile(b.0)) else {
            return;
        };
        let Ok(series) = Series::new(best_of) else {
            return;
        };
        let we_won = a.1 > b.1;
        let chance = self.model.series_chance(&us, &them, &series);
        scores.expected += chance.max(1.0 - chance);
        scores.favourite.add((chance >= 0.5) == we_won);
        let better = self.record(a.0) >= self.record(b.0);
        scores.better_record.add(better == we_won);
    }

    /// The share of its latest games `team` won.
    fn record(&self, team: &TeamId) -> f32 {
        let side = |g: &GameRecord| g.teams.iter().find(|(id, _, _)| id == team).map(|t| t.2);
        let latest = self
            .known
            .iter()
            .rev()
            .filter(|g| g.game.valid && side(g).is_some());
        let latest: Vec<bool> = latest
            .take(POOL_GAMES)
            .map(|g| g.winner == side(g))
            .collect();
        latest.iter().filter(|won| **won).count() as f32 / latest.len().max(1) as f32
    }
}

/// How often the favourite won its series.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct SeriesScores {
    pub favourite: HitRate,
    /// The team that won more of its latest games.
    pub better_record: HitRate,
    /// How often the favourites were expected to win.
    pub expected: f32,
}

/// The held-out series, scored in different ways.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Results {
    pub all: Scores,
    /// First games of a series, and later ones, drafted under Fearless locks.
    pub game1: Scores,
    pub later: Scores,
    /// Games of the latest year in the data.
    pub this_year: Scores,
    /// All of them, when the match data is a week or a month old.
    pub week_old: Scores,
    pub month_old: Scores,
    /// Each player's champion as forecast before its game, one game earlier, two, and three
    /// or more.
    pub next_games: [Compared; 4],
    pub series: SeriesScores,
}

/// Scores `weights` on the held-out series. A held-out series may be known when a later
/// one is drafted, as it would be in the app.
pub fn evaluate(
    games: &[GameRecord],
    champions: &Champions,
    weights: Weights,
    k: usize,
) -> Results {
    let latest = games.iter().map(|g| &g.date).max();
    let year = latest.and_then(|d| d.get(..4)).unwrap_or_default();
    let this_year = |g: &GameRecord| g.date.starts_with(year);
    let game1 = |g: &GameRecord| g.game.game_number == 1;
    let held_out: Vec<&GameRecord> = games
        .iter()
        .filter(|g| g.game.valid && is_test(&g.game.series_id))
        .collect();
    let start = |of: &dyn Fn(&GameRecord) -> bool| Scores {
        games: held_out.iter().filter(|g| of(g)).count() as u32,
        ..Scores::default()
    };
    let mut results = Results {
        all: start(&|_| true),
        game1: start(&game1),
        later: start(&|g| !game1(g)),
        this_year: start(&this_year),
        week_old: start(&|_| true),
        month_old: start(&|_| true),
        ..Results::default()
    };
    let replay = |days_behind| Replay {
        champions,
        weights,
        days_behind,
        min_games: 0,
    };
    replay(0).run(games, is_test, |d| {
        let mut one = Scores::default();
        d.score(k, &mut one);
        results.all.add(&one);
        if game1(d.game) {
            results.game1.add(&one);
        } else {
            results.later.add(&one);
        }
        if this_year(d.game) {
            results.this_year.add(&one);
        }
    });
    for (scores, days) in [(&mut results.week_old, 7), (&mut results.month_old, 30)] {
        replay(days).run(games, is_test, |d| d.score(k, scores));
    }
    replay(0).each_series(games, is_test, |before| {
        before.score_next_games(k, &mut results.next_games);
        before.score_series(&mut results.series);
    });
    let series = &mut results.series;
    series.expected /= series.favourite.total.max(1) as f32;
    results
}

impl Scores {
    /// Adds the decisions, not the games.
    fn add(&mut self, other: &Scores) {
        self.bans.add(&other.bans);
        self.picks_in_role.add(&other.picks_in_role);
        self.picks.add(&other.picks);
    }
}

impl Compared {
    fn add(&mut self, other: &Compared) {
        for (mine, more) in [
            (&mut self.model, &other.model),
            (&mut self.unknown_team, &other.unknown_team),
            (&mut self.popular, &other.popular),
            (&mut self.most_played, &other.most_played),
        ] {
            mine.hits += more.hits;
            mine.total += more.total;
        }
    }
}

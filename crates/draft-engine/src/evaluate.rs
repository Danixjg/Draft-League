//! How good the suggestions are: replays past drafts, each with a model that knows only
//! the games of earlier series, as the app would have on that day.

use crate::history::{bans_before, by_series, fearless_locks, role_played, History};
use crate::model::{DraftModel, Weights};
use crate::state::{is_skipped_ban, DraftState};
use crate::team::{TeamProfile, Teams};
use champions::Champions;
use core_model::split::is_test;
use core_model::{day, ActionKind, ChampionId, DraftAction, GameRecord, Role, SeriesId, Side};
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
                let valid = series.iter().filter(|g| g.game.valid);
                valid.for_each(|g| replay_game(&model, &known, &series, g, &mut f));
            }
            waiting.push_back(series);
        }
    }
}

fn replay_game(
    model: &DraftModel,
    known: &[&GameRecord],
    series: &[&GameRecord],
    game: &GameRecord,
    f: &mut impl FnMut(&Decision<'_>),
) {
    let profiles = [Side::Blue, Side::Red].map(|side| {
        let (team, _, _) = game.teams.iter().find(|(_, _, s)| *s == side)?;
        TeamProfile::build(known, team)
    });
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
            self.score_simple(k, &open, |how| how.is_none(), c);
            return;
        }
        let picks = |role: Option<Role>, c: &mut Compared| {
            c.model.add(hit(model.pick_odds(s, self.teams, role)));
            c.unknown_team
                .add(hit(model.pick_odds(s, Teams::default(), role)));
            let open = role.map_or_else(|| model.open_roles(s, s.our_side), |r| vec![r]);
            let counts = |how: Option<Role>| how.is_some_and(|r| open.contains(&r));
            self.score_simple(k, &open, counts, c);
        };
        picks(None, &mut scores.picks);
        if self.role.is_some() {
            picks(self.role, &mut scores.picks_in_role);
        }
    }

    /// The two lists that need no model: `counts` says which way of being taken counts as
    /// popular, `roles` whose picks count.
    fn score_simple(
        &self,
        k: usize,
        roles: &[Role],
        counts: impl Fn(Option<Role>) -> bool,
        c: &mut Compared,
    ) {
        let history = self.model.history();
        let popular = history.recent(counts);
        let picks = |id: &ChampionId| -> u32 {
            let players = self.about.map(|t| t.players_of(id, roles));
            players.iter().flatten().map(|(_, e)| e.picks).sum()
        };
        let mut open = self.model.available(self.draft);
        let mut top = |by: &dyn Fn(usize) -> (u32, u32)| {
            open.sort_by_key(|&i| (std::cmp::Reverse(by(i)), i));
            open.iter()
                .take(k)
                .any(|&i| history.roster()[i] == self.taken.champion)
        };
        c.popular.add(top(&|i| (popular[i], 0)));
        let picked: Vec<u32> = history.roster().iter().map(picks).collect();
        c.most_played.add(top(&|i| (picked[i], popular[i])));
    }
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

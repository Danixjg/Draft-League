//! Does knowing the opponent help? Replays past drafts with each team's profile
//! as it was before the series, and sets the opponent weights only if they gain
//! top-k hits (specs/10-opponent-draft.md, "The test that decides").

use crate::metrics::{is_validation_series, without_validation, HitRate};
use crate::model::{DraftModel, Suggestion, Weights};
use crate::opponent::{Opponent, OpponentProfile};
use crate::state::{is_skipped_ban, DraftState};
use champions::Champions;
use core_model::split::is_test;
use core_model::{ActionKind, ChampionId, GameRecord, SeriesId, Side, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Weights tried for each opponent term.
pub const OPPONENT_WEIGHTS: [f32; 5] = [0.0, 0.5, 1.0, 2.0, 4.0];
/// A weight must raise the hit rate by at least this much, on the validation series
/// and again on the test series. One of the two alone can be luck.
pub const MIN_GAIN: f32 = 0.01;

/// The same decisions with the opponent ignored, used, and replaced by a team that
/// isn't playing. Any team's history says what is popular; only a gain over the
/// stranger comes from knowing *this* opponent.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Gain {
    pub without: HitRate,
    pub with: HitRate,
    pub stranger: HitRate,
}

impl Gain {
    /// How much "with" beats the better of the other two, as a rate.
    fn margin(&self) -> f32 {
        self.with.rate() - self.without.rate().max(self.stranger.rate())
    }
}

/// Game 1 and the later games of a series, which are drafted under Fearless locks.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct ByGame {
    pub game1: Gain,
    pub later: Gain,
}

/// How one weight was decided.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct Choice {
    /// Best weight on the validation series (0 below [`MIN_GAIN`]).
    pub candidate: f32,
    /// The weight in the model: the candidate, or 0 if it didn't gain as much on the
    /// test series.
    pub weight: f32,
    pub validation: Gain,
}

/// Held-out results. "With" uses the candidate weights, even one that was
/// then set to 0.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct OpponentReport {
    pub pool: Choice,
    pub ban_habit: Choice,
    /// Bans, knowing the other team's pools.
    pub bans: ByGame,
    /// Picks, knowing the picking team's pools (any role).
    pub picks: ByGame,
    /// Bans, knowing the banning team's habits.
    pub likely_bans: ByGame,
    /// Team drafts whose team had earlier games.
    pub history: HitRate,
    /// Real picks in later games of a champion hard Fearless would have locked.
    /// Should be near 0.
    pub locked_picks: HitRate,
}

/// One past draft with what was known before its series.
#[derive(Clone, Debug)]
pub struct ReplayCase<'a> {
    pub game: &'a GameRecord,
    /// Champions both teams picked earlier in the series.
    pub locked: HashSet<ChampionId>,
    /// `[blue, red]`, from games of earlier series only.
    pub profiles: [Option<OpponentProfile>; 2],
    /// A team of the latest earlier game that isn't in this one.
    pub stranger: Option<OpponentProfile>,
}

/// The valid games that `keep` selects, from `games` in playing order.
pub fn replay_cases(
    games: &[GameRecord],
    keep: impl Fn(&GameRecord) -> bool,
) -> Vec<ReplayCase<'_>> {
    let mut first_of: HashMap<&SeriesId, usize> = HashMap::new();
    for (i, g) in games.iter().enumerate() {
        first_of.entry(&g.game.series_id).or_insert(i);
    }
    games
        .iter()
        .filter(|g| g.game.valid && keep(g))
        .map(|g| {
            let start = first_of.get(&g.game.series_id).copied().unwrap_or(0);
            let before: Vec<&GameRecord> = games[..start].iter().collect();
            let profile = |side: Side| {
                let (team, _, _) = g.teams.iter().find(|(_, _, s)| *s == side)?;
                OpponentProfile::build(&before, team)
            };
            let playing = |t: &TeamId| g.teams.iter().any(|(id, _, _)| id == t);
            let stranger = before
                .iter()
                .rev()
                .filter(|e| e.game.valid)
                .flat_map(|e| &e.teams)
                .map(|(id, _, _)| id)
                .find(|id| !playing(id))
                .and_then(|id| OpponentProfile::build(&before, id));
            let locked = games[start..]
                .iter()
                .filter(|e| {
                    e.game.series_id == g.game.series_id
                        && e.game.session == g.game.session
                        && e.game.valid
                        && e.game.game_number < g.game.game_number
                })
                .flat_map(|e| &e.draft.actions)
                .filter(|a| a.kind == ActionKind::Pick)
                .map(|a| a.champion.clone())
                .collect();
            ReplayCase {
                game: g,
                locked,
                profiles: [profile(Side::Blue), profile(Side::Red)],
                stranger,
            }
        })
        .collect()
}

/// Whose history a replay uses for the opponent.
#[derive(Clone, Copy)]
enum History {
    Theirs,
    Stranger,
}

impl ReplayCase<'_> {
    fn known(&self, side: Side, history: History) -> Option<Opponent<'_>> {
        let profile = match (history, side) {
            (History::Theirs, Side::Blue) => self.profiles[0].as_ref(),
            (History::Theirs, Side::Red) => self.profiles[1].as_ref(),
            (History::Stranger, _) => self.stranger.as_ref(),
        }?;
        Some(Opponent { side, profile })
    }
}

/// Top-k hits of one replay, `[game 1, later games]`.
#[derive(Clone, Copy, Debug, Default)]
struct Hits {
    bans: [HitRate; 2],
    picks: [HitRate; 2],
    likely_bans: [HitRate; 2],
}

/// Every real ban and pick of the cases, checked against the top `k`
/// suggestions with the opponent weights `pool` and `ban_habit`.
fn replay(
    model: &DraftModel,
    cases: &[ReplayCase<'_>],
    history: History,
    [pool, ban_habit]: [f32; 2],
    k: usize,
) -> Hits {
    let model = model.clone().with_weights(Weights {
        pool,
        ban_habit,
        ..model.weights
    });
    let mut hits = Hits::default();
    for case in cases {
        let phase = usize::from(case.game.game.game_number > 1);
        let mut s = DraftState::new(case.game.draft.format, Side::Blue);
        s.locked = case.locked.clone();
        for a in &case.game.draft.actions {
            if !is_skipped_ban(a) {
                let has = |l: Vec<Suggestion>| l.iter().any(|x| x.champion == a.champion);
                s.our_side = a.side;
                let own = case.known(a.side, history);
                match a.kind {
                    ActionKind::Ban => {
                        let other = case.known(a.side.opponent(), history);
                        hits.bans[phase].add(has(model.suggest_bans_against(&s, other, k)));
                        hits.likely_bans[phase].add(has(model.suggest_bans_against(&s, own, k)));
                    }
                    // Any role: the App doesn't know which player picks next either.
                    ActionKind::Pick => {
                        hits.picks[phase].add(has(model.suggest_picks_against(&s, own, None, k)));
                    }
                }
            }
            // Real drafts are already legal; keep going even if a feed has a duplicate.
            s.actions.push(a.clone());
        }
    }
    hits
}

/// Both kinds of hits the `pool` weight affects.
fn pool_hits(h: &Hits) -> HitRate {
    sum(&[h.bans[0], h.bans[1], h.picks[0], h.picks[1]])
}

fn ban_habit_hits(h: &Hits) -> HitRate {
    sum(&h.likely_bans)
}

fn sum(all: &[HitRate]) -> HitRate {
    HitRate {
        hits: all.iter().map(|h| h.hits).sum(),
        total: all.iter().map(|h| h.total).sum(),
    }
}

/// Replays of the same cases: opponent ignored, used, and replaced by a stranger.
struct Runs {
    without: Hits,
    with: Hits,
    stranger: Hits,
}

impl Runs {
    fn gain(&self, of: impl Fn(&Hits) -> HitRate) -> Gain {
        Gain {
            without: of(&self.without),
            with: of(&self.with),
            stranger: of(&self.stranger),
        }
    }

    fn by_game(&self, of: impl Fn(&Hits) -> [HitRate; 2]) -> ByGame {
        ByGame {
            game1: self.gain(|h| of(h)[0]),
            later: self.gain(|h| of(h)[1]),
        }
    }
}

/// The weight with the most hits (the smallest of equals), or 0 when it gains
/// less than [`MIN_GAIN`] over ignoring the opponent or over a stranger.
fn choose(runs: &[(f32, Runs)], of: fn(&Hits) -> HitRate) -> Choice {
    let mut best = (0.0, Gain::default());
    for (w, r) in runs {
        let g = r.gain(of);
        if best.1.with.total == 0 || g.with.hits > best.1.with.hits {
            best = (*w, g);
        }
    }
    let (weight, validation) = best;
    let candidate = if validation.margin() >= MIN_GAIN {
        weight
    } else {
        0.0
    };
    Choice {
        candidate,
        weight: candidate,
        validation,
    }
}

/// Sets `model`'s opponent weights from the validation series, confirms them on the
/// test series and reports both. `games` are in playing order; the other weights
/// stay as they are.
pub fn tune_opponent(
    model: &mut DraftModel,
    games: &[GameRecord],
    champions: &Champions,
    k: usize,
) -> OpponentReport {
    // Chosen without the validation series in the statistics, like the other weights.
    let partial =
        DraftModel::train(&without_validation(games), champions).with_weights(model.weights);
    // Test series stay out of the choice entirely, even as history.
    let training: Vec<GameRecord> = games
        .iter()
        .filter(|g| !is_test(&g.game.series_id))
        .cloned()
        .collect();
    let validation = replay_cases(&training, |g| is_validation_series(&g.game.series_id));
    let base = replay(&partial, &validation, History::Theirs, [0.0, 0.0], k);
    let runs: Vec<(f32, Runs)> = OPPONENT_WEIGHTS
        .iter()
        .map(|&w| {
            let run = |history| replay(&partial, &validation, history, [w, w], k);
            let runs = Runs {
                without: base,
                with: run(History::Theirs),
                stranger: run(History::Stranger),
            };
            (w, runs)
        })
        .collect();
    let mut pool = choose(&runs, pool_hits);
    let mut ban_habit = choose(&runs, ban_habit_hits);

    let test = replay_cases(games, |g| is_test(&g.game.series_id));
    let candidates = [pool.candidate, ban_habit.candidate];
    let held_out = Runs {
        without: replay(model, &test, History::Theirs, [0.0, 0.0], k),
        with: replay(model, &test, History::Theirs, candidates, k),
        stranger: replay(model, &test, History::Stranger, candidates, k),
    };
    if held_out.gain(pool_hits).margin() < MIN_GAIN {
        pool.weight = 0.0;
    }
    if held_out.gain(ban_habit_hits).margin() < MIN_GAIN {
        ban_habit.weight = 0.0;
    }
    model.weights.pool = pool.weight;
    model.weights.ban_habit = ban_habit.weight;

    let mut history = HitRate::default();
    let mut locked_picks = HitRate::default();
    for case in &test {
        for p in &case.profiles {
            history.add(p.is_some());
        }
        if case.game.game.game_number > 1 {
            for a in &case.game.draft.actions {
                if a.kind == ActionKind::Pick {
                    locked_picks.add(case.locked.contains(&a.champion));
                }
            }
        }
    }
    OpponentReport {
        pool,
        ban_habit,
        bans: held_out.by_game(|h| h.bans),
        picks: held_out.by_game(|h| h.picks),
        likely_bans: held_out.by_game(|h| h.likely_bans),
        history,
        locked_picks,
    }
}

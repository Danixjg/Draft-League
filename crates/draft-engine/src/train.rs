//! Training end to end: games → model + held-out results, written under the
//! cache directory. Used by `cargo setup`.

use crate::chance::leads;
use crate::course::{lead_reasons, FROM_S};
use crate::evaluate::{evaluate, Decision, Replay, Results};
use crate::logit::{self, Choice};
use crate::model::{is_last_bans, is_last_picks, DraftModel, Weights};
use crate::state::DraftState;
use crate::store::{write_atomic, ModelError, DRAFT_METRICS_FILE, DRAFT_MODEL_FILE, MODEL_FORMAT};
use champions::Champions;
use core_model::split::is_test;
use core_model::{ActionKind, GameRecord, Role, Side, COURSE_STEP_S};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Suggestions per turn that the metrics count as a hit.
pub const METRIC_K: usize = 5;

/// Where training writes its outputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputPaths {
    pub model: PathBuf,
    pub metrics: PathBuf,
}

impl OutputPaths {
    /// `<cache>/models/draft.bin` and `<cache>/metrics/draft.json`.
    pub fn under(cache: &Path) -> Self {
        OutputPaths {
            model: cache.join(DRAFT_MODEL_FILE),
            metrics: cache.join(DRAFT_METRICS_FILE),
        }
    }
}

/// What training reports (written to `metrics/draft.json`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DraftReport {
    /// Model file format the model was saved in.
    pub format: u32,
    pub k: usize,
    pub weights: Weights,
    /// Games the saved model knows.
    pub games: u32,
    /// How good it is on the held-out series.
    pub results: Results,
}

/// A game under way is looked at this often: moments closer together say nearly the same.
const LOOK_EVERY_S: u32 = 120;

/// Drafts from before the model knew this many games teach it nothing.
const MIN_GAMES: u32 = 50;

/// The weights that explain the drafts of the training series best. Each draft is seen
/// with only the games before it. Held-out series are left out entirely.
pub fn learn_weights(games: &[GameRecord], champions: &Champions) -> Weights {
    let training: Vec<GameRecord> = games
        .iter()
        .filter(|g| !is_test(&g.game.series_id))
        .cloned()
        .collect();
    let mut picks: [Vec<Choice<4>>; 2] = Default::default();
    let mut bans: [Vec<Choice<6>>; 2] = Default::default();
    let mut next: Vec<Choice<2>> = Vec::new();
    let replay = Replay {
        champions,
        weights: Weights::default(),
        days_behind: 0,
        min_games: MIN_GAMES,
    };
    replay.run(
        &training,
        |_| true,
        |d| {
            let (model, s) = (d.model, d.draft);
            let profile = d.about;
            let open = model.available(s);
            let taken = open
                .iter()
                .position(|&i| model.candidates()[i] == d.taken.champion);
            // A duplicate in the feed isn't a choice.
            let Some(taken) = taken else { return };
            match (d.taken.kind, d.role) {
                (ActionKind::Pick, Some(role)) => {
                    let reasons = model.pick_reasons(s, s.our_side, profile, role);
                    let options = open.iter().map(|&i| reasons[i]).collect();
                    picks[usize::from(is_last_picks(s))].push(Choice { options, taken });
                    next.extend(before_the_draft(d, role));
                }
                (ActionKind::Pick, None) => {}
                (ActionKind::Ban, _) => {
                    let roles = model.open_roles(s, s.our_side.opponent());
                    let reasons = model.ban_reasons(s, profile, &roles);
                    let options = open.iter().map(|&i| reasons[i]).collect();
                    bans[usize::from(is_last_bans(s))].push(Choice { options, taken });
                }
            }
        },
    );
    let mut wins: Vec<Choice<2>> = Vec::new();
    replay.each_series(
        &training,
        |_| true,
        |before| {
            for (g, first) in before
                .valid()
                .zip([true].into_iter().chain(std::iter::repeat(false)))
            {
                let [Some(blue), Some(red)] = before.profiles(g) else {
                    continue;
                };
                let Some(winner) = g.winner else { continue };
                wins.push(Choice {
                    options: vec![leads(before.model, &blue, &red, first), [0.0; 2]],
                    taken: usize::from(winner == Side::Red),
                });
            }
        },
    );
    let course: Vec<Choice<2>> = training
        .iter()
        .filter(|g| g.game.valid)
        .flat_map(under_way)
        .collect();
    let default = Weights::default();
    Weights {
        pick: std::array::from_fn(|i| logit::fit(&picks[i]).unwrap_or(default.pick[i])),
        ban: std::array::from_fn(|i| logit::fit(&bans[i]).unwrap_or(default.ban[i])),
        next: logit::fit(&next).unwrap_or(default.next),
        win: logit::fit(&wins).unwrap_or(default.win),
        course: logit::fit(&course).unwrap_or(default.course),
    }
}

/// Who won, as a choice made at moments of the game from the gold lead then.
fn under_way(game: &GameRecord) -> Vec<Choice<2>> {
    let Some(winner) = game.winner else {
        return Vec::new();
    };
    let gold = game.course.gold();
    (FROM_S..)
        .step_by(LOOK_EVERY_S as usize)
        .map_while(|t| Some((t, *gold.get((t / COURSE_STEP_S) as usize)?)))
        .map(|(t, gold)| Choice {
            options: vec![lead_reasons(gold, t), [0.0; 2]],
            taken: usize::from(winner == Side::Red),
        })
        .collect()
}

/// The same pick as a choice made before the draft, when nothing but Fearless ruled
/// champions out.
fn before_the_draft(d: &Decision<'_>, role: Role) -> Option<Choice<2>> {
    let habits = d.model.habits(d.about, role);
    let mut start = DraftState::new(d.taken.side);
    start.locked = d.draft.locked.clone();
    let open = d.model.available(&start);
    let is_it = |i: &usize| d.model.candidates()[*i] == d.taken.champion;
    Some(Choice {
        taken: open.iter().position(is_it)?,
        options: open.into_iter().map(|i| habits[i]).collect(),
    })
}

/// Learns the weights, scores them on the held-out series, and gives a model that knows
/// every game, held-out ones too: a coach drafts with everything played so far.
pub fn fit(games: &[GameRecord], champions: &Champions) -> (DraftModel, DraftReport) {
    let weights = learn_weights(games, champions);
    let model = DraftModel::train(games, champions).with_weights(weights);
    let report = DraftReport {
        format: MODEL_FORMAT,
        k: METRIC_K,
        weights,
        games: model.games(),
        results: evaluate(games, champions, weights, METRIC_K),
    };
    (model, report)
}

/// [`fit`] on `games` (in playing order), then saves the model and the report.
pub fn train_and_report(
    games: &[GameRecord],
    champions: &Champions,
    out: &OutputPaths,
) -> Result<DraftReport, ModelError> {
    let (model, report) = fit(games, champions);
    model.save(&out.model)?;
    let json = serde_json::to_vec_pretty(&report).map_err(|source| ModelError::Json {
        path: out.metrics.clone(),
        source,
    })?;
    write_atomic(&out.metrics, &json)?;
    Ok(report)
}

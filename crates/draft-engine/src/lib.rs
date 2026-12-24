//! Ban and pick suggestions, series and opponents (specs/03-draft.md, specs/10).
//!
//! One scoring core ([`DraftModel`]) with two views: [`DraftModel::suggest_bans`] and
//! [`DraftModel::suggest_picks`]. Every suggestion carries [`Evidence`] with sample
//! sizes. The App loads the trained model with [`DraftModel::load`] from
//! `<cache>/`[`DRAFT_MODEL_FILE`]; `cargo setup` trains it and writes it there, with its
//! held-out results in `<cache>/`[`DRAFT_METRICS_FILE`].

mod state;

pub use state::{is_skipped_ban, DraftError, DraftState, Turn, NO_BAN};
mod model;

pub use model::{
    is_training_draft, ChampStats, DraftModel, Evidence, EvidenceKind, Suggestion, Weights,
    MIN_RESPONSE_SAMPLE, ROLES,
};
mod opponent;

pub use opponent::{Opponent, OpponentProfile, PlayerPool, PoolEntry, POOL_GAMES};
mod series;

pub use series::{Series, SeriesError, SeriesGame, UsedChampion};
mod metrics;

pub use metrics::{
    is_test_draft, is_validation_draft, is_validation_series, DraftMetrics, HitRate,
};
mod replay;

pub use replay::{
    replay_cases, tune_opponent, ByGame, Choice, Gain, OpponentReport, ReplayCase, MIN_GAIN,
    OPPONENT_WEIGHTS,
};
mod store;

pub use store::{ModelError, DRAFT_METRICS_FILE, DRAFT_MODEL_FILE, MODEL_FORMAT, MODEL_MAGIC};
mod train;

pub use train::{fit, train_and_report, DraftReport, OutputPaths, METRIC_K};

//! Ban and pick suggestions, series and opponents (specs/03-draft.md, specs/10).
//!
//! One scoring core ([`DraftModel`]) with two views: [`DraftModel::suggest_bans`] and
//! [`DraftModel::suggest_picks`]. Every suggestion carries [`Evidence`] with sample
//! sizes. The App loads the trained model with [`DraftModel::load`] from
//! `<cache>/`[`DRAFT_MODEL_FILE`]; `cargo setup` trains it and writes it there, with its
//! held-out results in `<cache>/`[`DRAFT_METRICS_FILE`].

mod state;

pub use state::{is_skipped_ban, DraftError, DraftState, EarlierBan, Turn, NO_BAN};
mod history;

pub use history::{ChampStats, RECENT_GAMES};
mod logit;
mod model;

pub use model::{DraftModel, Evidence, EvidenceKind, Suggestion, Weights, ROLES};
mod team;

pub use team::{PlayerPool, PoolEntry, TeamProfile, Teams, POOL_GAMES};
mod series;

pub use series::{Series, SeriesError, SeriesGame, UsedChampion};
mod chance;
mod course;

pub use course::{swings, Swing, Swings};
mod evaluate;

pub use evaluate::{evaluate, Compared, HitRate, Results, Scores, SeriesScores};
mod later;

pub use later::NextGames;
mod store;

pub use store::{ModelError, DRAFT_METRICS_FILE, DRAFT_MODEL_FILE, MODEL_FORMAT, MODEL_MAGIC};
mod train;

pub use train::{fit, learn_weights, train_and_report, DraftReport, OutputPaths, METRIC_K};

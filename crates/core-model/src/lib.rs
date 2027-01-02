//! Shared types for Breaking League. Pure data, no I/O.
//!
//! Every other crate builds on these (see `specs/01-foundation.md`), so change them
//! in a PR of their own.

pub mod course;
pub mod date;
pub mod draft;
pub mod game;
pub mod ids;
pub mod split;

pub use course::{Course, Death, Objective, Taken, COURSE_STEP_S};
pub use date::day;
pub use draft::{ActionKind, Draft, DraftAction};
pub use game::{FirstObjective, GameRecord, GameRef, ObjectiveKind, Participant};
pub use ids::{ChampionId, GameId, PlayerId, Role, SeriesId, Side, TeamId};

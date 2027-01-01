//! GRID event feeds -> `GameRecord` (`specs/02-data.md`).
//!
//! Reads Cloud9's local clone of the GRID data (`STL_DATA_DIR`, default
//! `../stl-hackathon-2026-grid-starter`), streaming each `.jsonl.zst` feed line by line.
//!
//! - [`envelope`] — envelopes and events, split into feed sessions ([`FeedReader`]).
//! - [`record`] — drafts, teams, participants and winner per game ([`read_series`]).
//! - `firsts` — who takes the first of each objective, and when.
//! - `course` — gold, deaths and objectives over the game.
//! - [`roles`] — role inference for `Participant::role`.
//! - [`index`] — `lol/series.csv`.
//! - [`source`] — [`GridSource`], every game of the data folder.
//! - [`parallel`] — reading many feeds at once.

mod clock;
mod course;
pub mod envelope;
pub mod error;
mod firsts;
pub mod index;
pub mod parallel;
pub mod record;
pub mod roles;
pub mod source;

pub use envelope::{open_feed, Entity, Envelope, Event, FeedReader};
pub use error::GridError;
pub use index::{SeriesEntry, SeriesIndex};
pub use record::{read_series, SeriesData, SessionData};
pub use source::{data_dir_from_env, GridSource};

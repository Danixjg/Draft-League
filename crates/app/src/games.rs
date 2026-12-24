//! The pro games behind Scout and the opponent panel: every `GameRecord` from the GRID
//! data, with the series' event and date, loaded once in the background (reading every
//! feed takes a while) and reloaded when the data path changes.

use crate::scout::ScoutGame;
use grid_adapter::{parallel, GridSource};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Sent when a load of the games finishes (or fails); screens reload.
#[derive(Serialize, Deserialize, specta::Type, tauri_specta::Event, Clone, Debug)]
pub struct GamesReady {
    pub status: GamesStatus,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamesState {
    /// No GRID data folder is set or found.
    NoData,
    Loading,
    Ready,
    Failed,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct GamesStatus {
    pub state: GamesState,
    pub games: u32,
    /// What went wrong, or how many series could not be read.
    pub message: Option<String>,
}

#[derive(Default)]
struct Inner {
    /// Bumped on every load so an older load finishing late is ignored.
    generation: u64,
    status: Option<GamesStatus>,
    games: Arc<Vec<ScoutGame>>,
}

#[derive(Default)]
pub struct GameStore {
    inner: Mutex<Inner>,
}

impl GameStore {
    pub fn status(&self) -> GamesStatus {
        self.inner
            .lock()
            .ok()
            .and_then(|i| i.status.clone())
            .unwrap_or(GamesStatus {
                state: GamesState::NoData,
                games: 0,
                message: None,
            })
    }

    pub fn games(&self) -> Arc<Vec<ScoutGame>> {
        self.inner
            .lock()
            .map(|i| Arc::clone(&i.games))
            .unwrap_or_default()
    }

    /// Start a load; returns its generation, to pass to [`GameStore::finish`].
    pub fn begin(&self, has_data: bool) -> u64 {
        let Ok(mut i) = self.inner.lock() else {
            return 0;
        };
        i.generation += 1;
        i.games = Arc::default();
        i.status = Some(GamesStatus {
            state: if has_data {
                GamesState::Loading
            } else {
                GamesState::NoData
            },
            games: 0,
            message: None,
        });
        i.generation
    }

    /// Store a finished load unless a newer one started since. Returns the new
    /// status when it was stored.
    pub fn finish(
        &self,
        generation: u64,
        result: Result<(Vec<ScoutGame>, Vec<String>), String>,
    ) -> Option<GamesStatus> {
        let mut i = self.inner.lock().ok()?;
        if i.generation != generation {
            return None;
        }
        let status = match result {
            Ok((games, errors)) => {
                let status = GamesStatus {
                    state: GamesState::Ready,
                    games: u32::try_from(games.len()).unwrap_or(u32::MAX),
                    message: (!errors.is_empty()).then(|| {
                        format!(
                            "{} series could not be read (first: {})",
                            errors.len(),
                            errors[0]
                        )
                    }),
                };
                i.games = Arc::new(games);
                status
            }
            Err(e) => GamesStatus {
                state: GamesState::Failed,
                games: 0,
                message: Some(e),
            },
        };
        i.status = Some(status.clone());
        Some(status)
    }
}

/// `YYYY-MM-DD` from the series' scheduled start (ISO 8601 in `series.csv`).
pub fn date_of(scheduled_start: &str) -> String {
    scheduled_start.chars().take(10).collect()
}

/// Read every series (skipping, and reporting, the ones that fail).
pub fn load_games(data_dir: &Path) -> Result<(Vec<ScoutGame>, Vec<String>), String> {
    let source = GridSource::new(data_dir).map_err(|e| e.to_string())?;
    let mut games = Vec::new();
    let mut errors = Vec::new();
    let read = source.each_series(parallel::background_threads(), &|_, _| {});
    for (entry, series) in source.index().entries.iter().zip(read) {
        match series {
            Ok(records) => games.extend(records.into_iter().map(|record| ScoutGame {
                record,
                event: entry.event.clone(),
                date: date_of(&entry.scheduled_start),
            })),
            Err(e) => errors.push(format!("{}: {e}", entry.series_id.0)),
        }
    }
    Ok((games, errors))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::games_cache::GamesCache;
    use crate::scout::tests::game;
    use core_model::Side;

    #[test]
    fn date_is_the_day_part_of_the_scheduled_start() {
        assert_eq!(date_of("2026-01-17T22:00:00Z"), "2026-01-17");
        assert_eq!(date_of("2026-01-17"), "2026-01-17");
        assert_eq!(date_of(""), "");
    }

    #[test]
    fn a_late_load_from_an_older_data_path_is_ignored() {
        let store = GameStore::default();
        assert_eq!(store.status().state, GamesState::NoData);
        let old = store.begin(true);
        let new = store.begin(true);
        assert_eq!(store.status().state, GamesState::Loading);
        let g = game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue);
        assert!(store
            .finish(old, Ok((vec![g.clone(), g.clone()], vec![])))
            .is_none());
        let s = store
            .finish(new, Ok((vec![g], vec!["s9: broken".into()])))
            .unwrap();
        assert_eq!((s.state, s.games), (GamesState::Ready, 1));
        assert!(s.message.unwrap().contains("s9: broken"));
        assert_eq!(store.games().len(), 1);
    }

    #[test]
    fn no_data_and_failures_are_reported() {
        let store = GameStore::default();
        let g = store.begin(false);
        assert_eq!(store.status().state, GamesState::NoData);
        let s = store.finish(g, Err("no series.csv".into())).unwrap();
        assert_eq!(s.state, GamesState::Failed);
        assert_eq!(s.message.as_deref(), Some("no series.csv"));
        assert!(store.games().is_empty());
    }

    #[test]
    fn a_missing_data_folder_is_an_error_not_a_panic() {
        let dir = crate::test_support::temp_dir("games-missing");
        assert!(load_games(&dir.join("nope")).is_err());
    }

    /// Reads the real GRID data (`STL_DATA_DIR`); run locally with `--ignored`.
    #[test]
    #[ignore]
    fn loads_the_grid_games() {
        let dir = grid_adapter::data_dir_from_env();
        let start = std::time::Instant::now();
        let (games, errors) = load_games(&dir).unwrap();
        eprintln!("from the feeds: {:?}", start.elapsed());
        assert!(errors.is_empty(), "{errors:?}");
        assert!(games.len() > 50);
        assert!(games
            .iter()
            .all(|g| g.date.len() == 10 && !g.event.is_empty()));
        // What later starts read instead.
        let cache = GamesCache::new(&crate::test_support::temp_dir("grid-games"), &dir, "test");
        cache.save(&games).unwrap();
        let start = std::time::Instant::now();
        assert!(cache.load().unwrap() == games);
        eprintln!("from the cache: {:?}", start.elapsed());
    }
}

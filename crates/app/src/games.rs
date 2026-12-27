//! The pro games behind Scout and the opponent panel: every `GameRecord` from the GRID
//! data, with the series' event and date, loaded once in the background (reading every
//! feed takes a while) and reloaded when the data path changes.

use core_model::GameRecord;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use views::match_data::MatchData;
use views::scout::{GamesState, GamesStatus};

/// Sent when a load of the games finishes (or fails); screens reload.
#[derive(Serialize, Deserialize, specta::Type, tauri_specta::Event, Clone, Debug)]
pub struct GamesReady {
    pub status: GamesStatus,
}

#[derive(Default)]
struct Inner {
    /// Bumped on every load so an older load finishing late is ignored.
    generation: u64,
    status: Option<GamesStatus>,
    games: Arc<Vec<GameRecord>>,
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

    pub fn games(&self) -> Arc<Vec<GameRecord>> {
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
        result: Result<(MatchData, Vec<String>), String>,
    ) -> Option<GamesStatus> {
        let mut i = self.inner.lock().ok()?;
        if i.generation != generation {
            return None;
        }
        let status = match result {
            Ok((data, errors)) => {
                let status = data.status(&errors);
                i.games = Arc::new(data.games);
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::games_cache::GamesCache;
    use core_model::Side;
    use views::testing::game;

    #[test]
    fn a_late_load_from_an_older_data_path_is_ignored() {
        let store = GameStore::default();
        assert_eq!(store.status().state, GamesState::NoData);
        let old = store.begin(true);
        let new = store.begin(true);
        assert_eq!(store.status().state, GamesState::Loading);
        let of = |games: usize| MatchData {
            games: vec![game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue); games],
            ..MatchData::default()
        };
        assert!(store.finish(old, Ok((of(2), vec![]))).is_none());
        let s = store
            .finish(new, Ok((of(1), vec!["s9: broken".into()])))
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

    /// Reads the real GRID data (`STL_DATA_DIR`); run locally with `--ignored`.
    #[test]
    #[ignore]
    fn loads_the_grid_games() {
        let dir = grid_adapter::data_dir_from_env();
        let start = std::time::Instant::now();
        let (data, errors) = views::load::load_games(&dir).unwrap();
        eprintln!("from the feeds: {:?}", start.elapsed());
        assert!(errors.is_empty(), "{errors:?}");
        assert!(data.unknown_champions.is_empty(), "{:?}", data.status(&[]));
        assert!(data.games.len() > 50);
        assert!(data
            .games
            .iter()
            .all(|g| g.date.len() == 10 && !g.event.is_empty()));
        // What later starts read instead.
        let cache = GamesCache::new(&crate::test_support::temp_dir("grid-games"), &dir, "test");
        cache.save(&data).unwrap();
        let start = std::time::Instant::now();
        assert!(cache.load().unwrap() == data);
        eprintln!("from the cache: {:?}", start.elapsed());
    }
}

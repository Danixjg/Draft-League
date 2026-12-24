//! `GridSource`: a data folder of GRID feeds.

use crate::envelope::open_feed;
use crate::error::GridError;
use crate::index::SeriesIndex;
use crate::parallel;
use crate::record::{read_series, SeriesData};
use champions::Champions;
use core_model::{GameRecord, SeriesId};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// `STL_DATA_DIR`, or `../stl-hackathon-2026-grid-starter` when unset.
pub fn data_dir_from_env() -> PathBuf {
    std::env::var_os("STL_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new("..").join("stl-hackathon-2026-grid-starter"))
}

pub struct GridSource {
    data_dir: PathBuf,
    index: SeriesIndex,
    champions: Champions,
}

impl GridSource {
    /// Opens the data at `data_dir` (reads `lol/series.csv`; feeds are read lazily).
    pub fn new(data_dir: impl Into<PathBuf>) -> Result<Self, GridError> {
        let data_dir = data_dir.into();
        Ok(Self {
            index: SeriesIndex::load(&data_dir)?,
            champions: Champions::load_bundled()?,
            data_dir,
        })
    }

    /// [`GridSource::new`] at [`data_dir_from_env`].
    pub fn from_env() -> Result<Self, GridError> {
        Self::new(data_dir_from_env())
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn index(&self) -> &SeriesIndex {
        &self.index
    }

    pub fn champions(&self) -> &Champions {
        &self.champions
    }

    /// Reads one series feed (all sessions).
    pub fn series(&self, id: &SeriesId) -> Result<SeriesData, GridError> {
        let entry = self
            .index
            .get(id)
            .ok_or_else(|| GridError::UnknownSeries(id.0.clone()))?;
        let feed = open_feed(&entry.path(&self.data_dir))?;
        let mut series = read_series(&id.0, feed, &self.champions)?;
        for game in series.sessions.iter_mut().flat_map(|s| &mut s.games) {
            game.event = entry.event.clone();
            game.date = entry.date().into();
        }
        Ok(series)
    }

    /// The games of every series, in `series.csv` order, read on up to `threads`
    /// threads. Invalid sessions are included (`GameRef::valid == false`); skip them in
    /// stats. `progress` is told how many series are done, of how many.
    pub fn each_series(
        &self,
        threads: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> Vec<Result<Vec<GameRecord>, GridError>> {
        let entries = &self.index.entries;
        let done = AtomicUsize::new(0);
        parallel::map(threads, entries, |e| {
            let games = self.series(&e.series_id).map(|s| s.into_games().collect());
            progress(done.fetch_add(1, Ordering::Relaxed) + 1, entries.len());
            games
        })
    }

    /// [`Self::each_series`] as one list, or the first error.
    pub fn games(
        &self,
        threads: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> Result<Vec<GameRecord>, GridError> {
        let series: Result<Vec<_>, _> = self.each_series(threads, progress).into_iter().collect();
        Ok(series?.into_iter().flatten().collect())
    }
}

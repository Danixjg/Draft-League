//! `GridSource`: the GRID implementation of `core_model::MatchSource`.

use crate::envelope::{open_feed, FeedReader, ZstdLines};
use crate::error::GridError;
use crate::index::SeriesIndex;
use crate::parallel;
use crate::record::{read_series, SeriesData};
use crate::timeline::{read_timeline, read_timelines};
use champions::Champions;
use core_model::{GameRecord, GameRef, MatchSource, SeriesId, Timeline};
use std::collections::HashMap;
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
        read_series(&id.0, self.open(id)?, &self.champions)
    }

    /// Timelines of several games of one series, reading its feed once.
    pub fn timelines(&self, games: &[GameRef]) -> Result<Vec<Timeline>, GridError> {
        let Some(first) = games.first() else {
            return Ok(Vec::new());
        };
        if let Some(g) = games.iter().find(|g| g.series_id != first.series_id) {
            return Err(GridError::UnknownGame(g.game_id.0.clone()));
        }
        read_timelines(self.open(&first.series_id)?, games, &self.champions)
    }

    /// Every game and timeline, read on up to `threads` threads and kept in memory:
    /// for work that goes through all of them more than once. `progress` is told how
    /// many series are done, of how many.
    pub fn load_all(
        &self,
        threads: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> Result<LoadedGames, GridError> {
        let entries = &self.index.entries;
        let done = AtomicUsize::new(0);
        let read = parallel::map(threads, entries, |e| {
            let games: Vec<GameRecord> = self.series(&e.series_id)?.into_games().collect();
            let refs: Vec<GameRef> = games.iter().map(|g| g.game.clone()).collect();
            // One unreadable timeline fails the shared pass: then keep the others.
            let timelines = self
                .timelines(&refs)
                .unwrap_or_else(|_| refs.iter().filter_map(|g| self.timeline(g).ok()).collect());
            progress(done.fetch_add(1, Ordering::Relaxed) + 1, entries.len());
            Ok((games, timelines))
        });
        let mut all = LoadedGames {
            games: Vec::new(),
            timelines: HashMap::new(),
        };
        for (games, timelines) in read.into_iter().collect::<Result<Vec<_>, GridError>>()? {
            all.games.extend(games);
            all.timelines
                .extend(timelines.into_iter().map(|t| (t.game.clone(), t)));
        }
        Ok(all)
    }

    fn open(&self, id: &SeriesId) -> Result<FeedReader<ZstdLines>, GridError> {
        let entry = self
            .index
            .get(id)
            .ok_or_else(|| GridError::UnknownSeries(id.0.clone()))?;
        open_feed(&entry.path(&self.data_dir))
    }
}

/// Games in memory, see [`GridSource::load_all`].
pub struct LoadedGames {
    games: Vec<GameRecord>,
    timelines: HashMap<GameRef, Timeline>,
}

impl MatchSource for LoadedGames {
    type Error = GridError;

    fn games(&self) -> Box<dyn Iterator<Item = Result<GameRecord, GridError>> + '_> {
        Box::new(self.games.iter().cloned().map(Ok))
    }

    fn timeline(&self, game: &GameRef) -> Result<Timeline, GridError> {
        self.timelines
            .get(game)
            .cloned()
            .ok_or_else(|| GridError::UnknownGame(game.game_id.0.clone()))
    }
}

impl MatchSource for GridSource {
    type Error = GridError;

    /// Every game in `series.csv` order, then session and game order. Invalid
    /// sessions are included (`GameRef::valid == false`); skip them in stats.
    fn games(&self) -> Box<dyn Iterator<Item = Result<GameRecord, GridError>> + '_> {
        Box::new(self.index.entries.iter().flat_map(move |e| {
            let games: Box<dyn Iterator<Item = Result<GameRecord, GridError>>> =
                match self.series(&e.series_id) {
                    Ok(s) => Box::new(s.into_games().map(Ok)),
                    Err(err) => Box::new(std::iter::once(Err(err))),
                };
            games
        }))
    }

    /// Reads the game's series feed and builds its timeline (see [`crate::timeline`]).
    fn timeline(&self, game: &GameRef) -> Result<Timeline, GridError> {
        read_timeline(self.open(&game.series_id)?, game, &self.champions)
    }
}

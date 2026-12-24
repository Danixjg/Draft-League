//! Every pro game out of the match data. Reading the feeds needs files and threads, so
//! this is the one part of the crate a browser can't run (feature `grid`).

use crate::scout::ScoutGame;
use grid_adapter::{parallel, GridSource};
use std::path::Path;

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

    #[test]
    fn date_is_the_day_part_of_the_scheduled_start() {
        assert_eq!(date_of("2026-01-17T22:00:00Z"), "2026-01-17");
        assert_eq!(date_of("2026-01-17"), "2026-01-17");
        assert_eq!(date_of(""), "");
    }

    #[test]
    fn a_missing_data_folder_is_an_error_not_a_panic() {
        assert!(load_games(Path::new("no-such-folder")).is_err());
    }
}

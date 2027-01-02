//! The trained model the app loads from the cache folder.

use champions::Champions;
use draft_engine::{DraftModel, OutputPaths};
use grid_adapter::GridSource;
use std::path::Path;
use std::time::Instant;

/// Whether the app can load the model under `cache`: not when it isn't trained yet, is
/// damaged, or was written by an older version.
pub fn trained(cache: &Path) -> bool {
    DraftModel::load(&OutputPaths::under(cache).model).is_ok()
}

/// Train on `data`, showing how far it is, unless the model is there. `again`: even then.
pub fn ensure(data: &Path, cache: &Path, again: bool) -> Result<(), String> {
    if trained(cache) && !again {
        println!("Already trained.");
        return Ok(());
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("Reading every match, then training on them…");
    let start = Instant::now();
    train(data, cache, threads, &|done, of| {
        if done % 100 == 0 || done == of {
            println!("  {done} of {of} ({})", minutes(start));
        }
    })?;
    println!(
        "Trained in {}. Settings in the app shows how good it is.",
        minutes(start)
    );
    Ok(())
}

pub fn minutes(since: Instant) -> String {
    let s = since.elapsed().as_secs();
    format!("{} min {:02} s", s / 60, s % 60)
}

/// Read every match of `data`, train on them, and write the model under `cache`.
/// `progress` is told how many matches are read, of how many.
pub fn train(
    data: &Path,
    cache: &Path,
    threads: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<(), String> {
    let source = GridSource::new(data).map_err(|e| e.to_string())?;
    let games = source.games(threads, progress).map_err(|e| e.to_string())?;
    if !games.iter().any(|g| g.game.valid) {
        return Err("there are no finished games in the match data".into());
    }
    let champions = Champions::load_bundled().map_err(|e| e.to_string())?;
    draft_engine::train_and_report(&games, &champions, &OutputPaths::under(cache))
        .map(drop)
        .map_err(|e| format!("could not train the draft model: {e}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[test]
    fn a_model_an_older_version_wrote_is_trained_again() {
        let cache = temp_dir("models");
        assert!(!trained(&cache), "never trained");
        let path = OutputPaths::under(&cache).model;
        let model = DraftModel::train(&[], &Champions::load_bundled().unwrap());
        model.save(&path).unwrap();
        assert!(trained(&cache));
        std::fs::write(&path, "old").unwrap();
        assert!(!trained(&cache));
    }

    #[test]
    fn without_games_it_says_so_and_writes_nothing() {
        let data = temp_dir("models-no-games");
        std::fs::create_dir_all(data.join("lol")).unwrap();
        let header = "series_id,event,stage,scheduled_start,teams,file\n";
        std::fs::write(data.join("lol").join("series.csv"), header).unwrap();
        let cache = temp_dir("models-none");
        let e = train(&data, &cache, 1, &|_, _| {}).unwrap_err();
        assert!(e.contains("no finished games"), "{e}");
        assert!(!trained(&cache));
    }
}

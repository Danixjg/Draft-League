//! Loading every game and timeline at once gives what reading them one by one gives.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::*;
use core_model::{GameId, GameRecord, MatchSource};
use grid_adapter::GridSource;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A data folder with one feed per entry of `feeds`, in order.
fn data(name: &str, feeds: &[String]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grid-load-all-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lol")).unwrap();
    let mut index = String::from("series_id,event,stage,scheduled_start,teams,file\n");
    for (i, text) in feeds.iter().enumerate() {
        let file = format!("lol/events_{i}_grid.jsonl.zst");
        index += &format!("{i},Cup,Final,2030-01-01T00:00:00Z,A vs B,{file}\n");
        write_feed(&dir.join(&file), text);
    }
    std::fs::write(dir.join("lol/series.csv"), index).unwrap();
    dir
}

fn write_feed(path: &Path, text: &str) {
    std::fs::write(path, zstd::encode_all(text.as_bytes(), 1).unwrap()).unwrap();
}

/// A series of games "g1", "g2", ….
fn series(games: usize) -> String {
    let ids: Vec<String> = (1..=games).map(|n| format!("g{n}")).collect();
    let mut events = vec![started_feed()];
    for id in &ids {
        events.push(started_game(id));
        events.extend(full_draft(id));
        events.push(kill(id, 200, "p-blue-0", "p-red-0"));
        events.push(team_won(id, BLUE, 1500));
    }
    let finished: Vec<_> = ids
        .iter()
        .map(|id| (id.as_str(), true, 1500, Some(BLUE)))
        .collect();
    events.push(full_state(&finished, true));
    feed(events)
}

fn games<S: MatchSource>(source: &S) -> Vec<GameRecord> {
    source.games().map(|g| g.unwrap()).collect()
}

#[test]
fn games_and_timelines_are_the_ones_read_one_by_one() {
    let dir = data("same", &[series(2), series(1), series(3)]);
    let source = GridSource::new(&dir).unwrap();
    let progress = Mutex::new(Vec::new());
    let loaded = source
        .load_all(3, &|done, of| progress.lock().unwrap().push((done, of)))
        .unwrap();

    let one_by_one = games(&source);
    assert_eq!(one_by_one.len(), 6);
    assert_eq!(games(&loaded), one_by_one, "in the same order");
    for g in &one_by_one {
        let timeline = loaded.timeline(&g.game).unwrap();
        assert!(!timeline.events.is_empty());
        assert_eq!(timeline, source.timeline(&g.game).unwrap());
    }

    let mut progress = progress.into_inner().unwrap();
    progress.sort_unstable();
    assert_eq!(progress, [(1, 3), (2, 3), (3, 3)]);

    let mut unknown = one_by_one[0].game.clone();
    unknown.game_id = GameId("nope".into());
    assert!(loaded.timeline(&unknown).is_err());
}

#[test]
fn a_feed_that_cannot_be_read_is_an_error() {
    let dir = data("broken", &[series(1), "not json\n".into()]);
    let source = GridSource::new(&dir).unwrap();
    assert!(source.load_all(2, &|_, _| {}).is_err());
}

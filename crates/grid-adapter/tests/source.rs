//! Reading every series at once gives what reading them one by one gives.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::*;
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

#[test]
fn games_are_the_ones_read_one_by_one() {
    let dir = data("same", &[series(2), series(1), series(3)]);
    let source = GridSource::new(&dir).unwrap();
    let progress = Mutex::new(Vec::new());
    let games = source
        .games(3, &|done, of| progress.lock().unwrap().push((done, of)))
        .unwrap();

    let one_by_one: Vec<_> = source
        .index()
        .entries
        .iter()
        .flat_map(|e| source.series(&e.series_id).unwrap().into_games())
        .collect();
    assert_eq!(one_by_one.len(), 6);
    assert_eq!(games, one_by_one, "in the same order");
    assert!(games.iter().all(|g| g.firsts.len() == 1));
    assert!(games
        .iter()
        .all(|g| (g.event.as_str(), g.date.as_str()) == ("Cup", "2030-01-01")));

    let mut progress = progress.into_inner().unwrap();
    progress.sort_unstable();
    assert_eq!(progress, [(1, 3), (2, 3), (3, 3)]);
}

#[test]
fn a_feed_that_cannot_be_read_is_an_error() {
    let dir = data("broken", &[series(1), "not json\n".into()]);
    let source = GridSource::new(&dir).unwrap();
    assert!(source.games(2, &|_, _| {}).is_err());
    let series = source.each_series(2, &|_, _| {});
    assert!(series[0].is_ok(), "the others can still be used");
    assert!(series[1].is_err());
}

#[test]
fn every_series_says_which_champions_it_could_not_place() {
    let new = series(2).replace("\"Lux\"", "\"Newchamp\"");
    let dir = data("unknown", &[series(1), new]);
    let source = GridSource::new(&dir).unwrap();
    let unknown: Vec<_> = source
        .each_series(2, &|_, _| {})
        .into_iter()
        .map(|s| s.unwrap().unresolved_champions)
        .collect();
    assert!(unknown[0].is_empty());
    assert_eq!(unknown[1], [("Newchamp".to_string(), 2)].into());
}

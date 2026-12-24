//! Held-out results on the real matches (`STL_DATA_DIR`):
//! `cargo test --release -p draft-engine --test metrics -- --ignored --nocapture`
#![allow(clippy::expect_used, clippy::unwrap_used)]

use draft_engine::fit;
use grid_adapter::GridSource;

#[test]
#[ignore = "needs GRID data; run with --release"]
fn the_model_beats_popularity_and_uses_the_opponent_on_held_out_series() {
    let source = GridSource::from_env().unwrap();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let games = source.games(threads, &|_, _| {}).unwrap();
    let (_, report) = fit(&games, source.champions());
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(report.beats_baseline());
    assert!(report.opponent.pool.weight > 0.0);
    // Nearly every later game follows Fearless, the only rule the app knows.
    assert!(report.opponent.locked_picks.rate() < 0.01);
}

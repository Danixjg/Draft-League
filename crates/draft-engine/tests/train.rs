//! End-to-end training (what `cargo setup` runs) on synthetic games.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::GameRecord;
use draft_engine::{
    fit, train_and_report, DraftModel, DraftReport, OutputPaths, METRIC_K, MODEL_FORMAT,
};
use std::path::{Path, PathBuf};
use synth::*;

fn base() -> Champions {
    Champions::load_bundled().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("draft-engine-train-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Training series plus held-out test series.
fn dataset() -> Vec<GameRecord> {
    let mut rng = Rng::new(11);
    let mut g = games(80, 6, &meta());
    g.extend(
        test_series(20)
            .iter()
            .map(|s| game(s, 1, true, &meta(), &mut rng)),
    );
    g
}

#[test]
fn output_paths_are_the_files_the_app_loads() {
    let out = OutputPaths::under(Path::new("cache"));
    assert_eq!(
        out.model,
        Path::new("cache").join("models").join("draft.bin")
    );
    assert_eq!(
        out.metrics,
        Path::new("cache").join("metrics").join("draft.json")
    );
}

#[test]
fn train_and_report_writes_a_loadable_model_and_metrics() {
    let dir = scratch("e2e");
    let out = OutputPaths::under(&dir);
    let g = dataset();
    let report = train_and_report(&g, &base(), &out).unwrap();

    let (expected, expected_report) = fit(&g, &base());
    assert_eq!(report, expected_report);
    assert_eq!(DraftModel::load(&out.model).unwrap(), expected);
    let written: DraftReport =
        serde_json::from_slice(&std::fs::read(&out.metrics).unwrap()).unwrap();
    assert_eq!(written, report);

    assert_eq!(report.format, MODEL_FORMAT);
    assert_eq!(report.k, METRIC_K);
    assert_eq!(report.weights, expected.weights);
    assert_eq!(report.results.all.games, 20);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_saved_model_knows_every_game() {
    let g = dataset();
    let (model, report) = fit(&g, &base());
    assert_eq!(model.games() as usize, g.len(), "held-out ones too");
    assert_eq!(report.games, model.games());
}

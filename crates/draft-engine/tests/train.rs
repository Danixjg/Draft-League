//! End-to-end training (what `cargo setup` runs) on synthetic games.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::{Course, GameRecord, Side};
use draft_engine::{
    fit, learn_weights, train_and_report, DraftModel, DraftReport, OutputPaths, Weights, METRIC_K,
    MODEL_FORMAT,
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

/// Half an hour in which `ahead` earns `edge` more tens of gold than the other side in
/// every step.
fn course(ahead: Side, edge: u16) -> Course {
    let step = [Side::Blue, Side::Red].map(|s| 280 + if s == ahead { edge } else { 0 });
    let mut earned = vec![step; 181];
    earned[0] = [250, 250];
    Course {
        length: 1800,
        earned,
        ..Course::default()
    }
}

/// [`dataset`], with gold in which the winner was always ahead.
fn with_gold() -> Vec<GameRecord> {
    let mut g = dataset();
    for (game, edge) in g.iter_mut().zip((2..30).cycle()) {
        game.course = course(game.winner.unwrap(), edge);
    }
    g
}

#[test]
fn gold_that_always_wins_is_learned_to_win() {
    let weights = learn_weights(&with_gold(), &base());
    assert_ne!(weights.course, Weights::default().course);
    let tenth_ahead = weights.game_chances(&vec![[11_000, 9_000]; 181]);
    assert!(tenth_ahead[180] > 0.9, "{:?}", weights.course);
}

#[test]
fn games_that_show_nothing_about_gold_leave_the_default() {
    let default = Weights::default().course;
    assert_eq!(learn_weights(&dataset(), &base()).course, default);
    let mut remade = with_gold();
    remade.iter_mut().for_each(|g| g.game.valid = false);
    assert_eq!(learn_weights(&remade, &base()).course, default);
    let mut open = with_gold();
    open.iter_mut().for_each(|g| g.winner = None);
    assert_eq!(learn_weights(&open, &base()).course, default);
}

#[test]
fn gold_teaches_nothing_but_the_course_weights() {
    let without = learn_weights(&dataset(), &base());
    let with = learn_weights(&with_gold(), &base());
    assert_eq!(
        with,
        Weights {
            course: with.course,
            ..without
        }
    );
}

#[test]
fn the_gold_of_a_held_out_series_changes_no_weight() {
    let mut changed = with_gold();
    let held_out = test_series(20);
    for g in changed
        .iter_mut()
        .filter(|g| held_out.contains(&g.game.series_id.0))
    {
        g.course = course(g.winner.unwrap().opponent(), 30);
    }
    assert_eq!(
        learn_weights(&changed, &base()),
        learn_weights(&with_gold(), &base())
    );
}

//! Held-out results on the real matches (`STL_DATA_DIR`):
//! `cargo test --release -p draft-engine --test metrics -- --ignored --nocapture`
#![allow(clippy::expect_used, clippy::unwrap_used)]

use core_model::{ActionKind, Side};
use draft_engine::{fit, DraftState};
use grid_adapter::GridSource;

#[test]
#[ignore = "needs GRID data; run with --release"]
fn every_real_draft_can_be_entered_in_the_app() {
    let source = GridSource::from_env().unwrap();
    let games = source.games(4, &|_, _| {}).unwrap();
    let (mut drafts, mut red_first, mut odd) = (0, 0, 0);
    for g in games.iter().filter(|g| g.draft.actions.len() == 20) {
        let pick = g.draft.actions.iter().find(|a| a.kind == ActionKind::Pick);
        let first = pick.unwrap().side;
        let mut s = DraftState::new(Side::Blue);
        s.arrange(Side::Blue, first == Side::Blue);
        let mut entered = g
            .draft
            .actions
            .iter()
            .map(|a| s.apply(a.side, a.kind, a.champion.clone()));
        odd += u32::from(!entered.all(|r| r.is_ok()));
        drafts += 1;
        red_first += u32::from(first == Side::Red);
    }
    println!("{drafts} drafts, red first in {red_first}, not in order {odd}");
    assert!(drafts > 1600 && red_first > 200);
    // GRID filed two neighbouring actions the wrong way round in two drafts.
    assert_eq!(odd, 2);
}

#[test]
#[ignore = "needs GRID data; run with --release"]
fn the_suggestions_beat_every_simple_list_on_held_out_series() {
    let source = GridSource::from_env().unwrap();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let games = source.games(threads, &|_, _| {}).unwrap();
    let (_, report) = fit(&games, source.champions());
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    let r = &report.results;
    for scores in [
        &r.all,
        &r.this_year,
        &r.game1,
        &r.later,
        &r.week_old,
        &r.month_old,
    ] {
        for compared in [scores.bans, scores.picks_in_role, scores.picks] {
            assert!(compared.beats_simple_lists(), "{compared:?}");
        }
    }
}

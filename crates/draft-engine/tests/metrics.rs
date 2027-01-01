//! Held-out results on the real matches (`STL_DATA_DIR`):
//! `cargo test --release -p draft-engine --test metrics -- --ignored --nocapture`
#![allow(clippy::expect_used, clippy::unwrap_used)]

use core_model::split::is_test;
use core_model::{ActionKind, Side};
use draft_engine::{fit, learn_weights, swings, DraftState};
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

#[test]
#[ignore = "needs GRID data; run with --release"]
fn the_chance_to_win_a_game_is_as_often_right_as_it_says() {
    let source = GridSource::from_env().unwrap();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let games = source.games(threads, &|_, _| {}).unwrap();
    let weights = learn_weights(&games, source.champions());
    // The leading side's chance from 50% to 100%, in tens: looks, chances added up, wins.
    let mut rows = [(0u32, 0.0f32, 0u32); 5];
    let (mut all, mut marked, mut none) = (0u32, 0u32, 0u32);
    for g in games.iter().filter(|g| g.game.valid) {
        let chances = weights.game_chances(&g.course.gold());
        if chances.is_empty() {
            continue;
        }
        let found = swings(&chances);
        all += 1;
        marked += u32::from(found.biggest.is_some());
        none += u32::from(found.shown.is_empty());
        let Some(winner) = g.winner.filter(|_| is_test(&g.game.series_id)) else {
            continue;
        };
        // Every minute from 5:00.
        for &blue in chances.iter().skip(30).step_by(6) {
            let (lead, leading) = if blue >= 0.5 {
                (blue, Side::Blue)
            } else {
                (1.0 - blue, Side::Red)
            };
            let row = &mut rows[((lead * 10.0) as usize).clamp(5, 9) - 5];
            row.0 += 1;
            row.1 += lead;
            row.2 += u32::from(leading == winner);
        }
    }
    let mut off = Vec::new();
    for (i, (looks, chance, won)) in rows.into_iter().enumerate() {
        let (chance, won) = (chance / looks as f32, won as f32 / looks as f32);
        println!(
            "{}-{}%: given {:.1}%, won {:.1}% ({looks} looks)",
            50 + 10 * i,
            60 + 10 * i,
            100.0 * chance,
            100.0 * won
        );
        // A row without looks is not a number, and fails too.
        if (chance - won).abs() > 0.05 || looks == 0 {
            off.push(i);
        }
    }
    let share = |n: u32| n as f32 / all as f32;
    println!(
        "{all} games: biggest swing marked in {:.1}%, no swing in {:.1}%",
        100.0 * share(marked),
        100.0 * share(none)
    );
    assert!(off.is_empty(), "rows more than 5 points off: {off:?}");
    assert!((0.21..=0.31).contains(&share(marked)));
    assert!(share(none) <= 0.05);
}

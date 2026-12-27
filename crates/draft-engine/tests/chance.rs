//! How likely a team is to win a series.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::{GameRecord, Side, TeamId};
use draft_engine::{learn_weights, DraftModel, DraftState, Series, TeamProfile, Weights};
use synth::*;

const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const C: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const D: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];
const BANS: [[&str; 5]; 2] = [
    ["Zed", "Zyra", "Zoe", "Zac", "Yasuo"],
    ["Yone", "Yorick", "Yuumi", "Zeri", "Ziggs"],
];

/// Game `n` of its own series.
fn game(n: usize, teams: [&str; 2], picks: [[&str; 5]; 2], winner: Side) -> GameRecord {
    let id = &train_series(n + 1)[n];
    exact_game(id, 1, teams, picks, BANS, Some(winner))
}

struct Known {
    model: DraftModel,
    x: TeamProfile,
    y: TeamProfile,
}

/// `[results, pool]` are what counts for a win.
fn known(games: &[GameRecord], win: [f32; 2]) -> Known {
    let refs: Vec<&GameRecord> = games.iter().collect();
    let profile = |t: &str| TeamProfile::build(&refs, &TeamId(t.into())).unwrap();
    let weights = Weights {
        win,
        ..Weights::default()
    };
    Known {
        model: DraftModel::train(games, &Champions::load_bundled().unwrap()).with_weights(weights),
        x: profile("X"),
        y: profile("Y"),
    }
}

impl Known {
    fn chance(&self, series: &Series) -> f32 {
        let ours = self.model.series_chance(&self.x, &self.y, series);
        let theirs = self
            .model
            .series_chance(&self.y, &self.x, &mirrored(series));
        assert!((ours + theirs - 1.0).abs() < 1e-5, "{ours} + {theirs}");
        ours
    }
}

/// The series seen by the other team.
fn mirrored(series: &Series) -> Series {
    let mut out = Series::new(series.best_of()).unwrap();
    for g in series.games() {
        out.finish_game(&full_draft(), g.we_won.map(|w| !w))
            .unwrap();
    }
    out
}

fn full_draft() -> DraftState {
    let mut s = DraftState::new(Side::Blue);
    for a in exact_game("d", 1, ["X", "Y"], [A, B], BANS, None)
        .draft
        .actions
    {
        s.apply(a.side, a.kind, a.champion).unwrap();
    }
    s
}

fn series(best_of: u8, results: &[Option<bool>]) -> Series {
    let mut s = Series::new(best_of).unwrap();
    for won in results {
        s.finish_game(&full_draft(), *won).unwrap();
    }
    s
}

#[test]
fn the_team_that_beats_the_others_is_the_favourite() {
    // X beats Z, and Z beats Y: they never met.
    let games: Vec<GameRecord> = (0..20)
        .map(|n| match n % 2 {
            0 => game(n, ["X", "Z"], [A, B], Side::Blue),
            _ => game(n, ["Y", "Z"], [A, B], Side::Red),
        })
        .collect();
    let k = known(&games, [1.0, 0.0]);
    let [one, three, five] = [1, 3, 5].map(|n| k.chance(&series(n, &[])));
    assert!(one > 0.6, "{one}");
    assert!(three > one && five > three, "a longer series suits them");
}

#[test]
fn equal_teams_have_equal_chances() {
    let games: Vec<GameRecord> = [Side::Blue, Side::Red]
        .into_iter()
        .enumerate()
        .map(|(n, won)| game(n, ["V", "W"], [A, B], won))
        .chain([game(2, ["X", "Q"], [A, B], Side::Blue)])
        .chain([game(3, ["Y", "R"], [A, B], Side::Blue)])
        .collect();
    let k = known(&games, [1.0, 1.0]);
    for n in [1, 3, 5] {
        assert!((k.chance(&series(n, &[])) - 0.5).abs() < 1e-6);
    }
}

#[test]
fn a_deeper_pool_counts_from_the_second_game() {
    // X's players have three champions each, Y's one.
    let games: Vec<GameRecord> = (0..12)
        .map(|n| game(n, ["X", "Y"], [[A, C, D][n % 3], B], Side::Blue))
        .collect();
    let k = known(&games, [0.0, 0.2]);
    assert_eq!(k.chance(&series(1, &[])), 0.5);
    let fresh = k.chance(&series(3, &[]));
    assert!(fresh > 0.55, "{fresh}");
}

#[test]
fn the_score_counts() {
    let games = [game(0, ["X", "Y"], [A, B], Side::Blue)];
    let k = known(&games, [0.0, 0.0]);
    let chance = |best_of, results: &[Option<bool>]| k.chance(&series(best_of, results));
    let (won, lost) = (Some(true), Some(false));
    assert!((chance(3, &[won]) - 0.75).abs() < 1e-6);
    assert!((chance(5, &[lost, lost]) - 0.125).abs() < 1e-6);
    assert!((chance(5, &[won, lost]) - 0.5).abs() < 1e-6);
    assert_eq!(chance(3, &[won, won]), 1.0);
    // A game without a result is one fewer to play. Two wins are still needed.
    assert!(
        (chance(3, &[None, won]) - 0.75).abs() < 1e-6,
        "level at worst"
    );
    assert!((chance(3, &[None, None, None]) - 0.5).abs() < 1e-6);
}

#[test]
fn what_counts_is_learned_from_past_games() {
    // The better team nearly always wins again.
    let games: Vec<GameRecord> = (0..200)
        .map(|n| {
            let won = if n % 10 == 0 { Side::Red } else { Side::Blue };
            game(n, ["X", "Y"], [A, B], won)
        })
        .collect();
    let base = Champions::load_bundled().unwrap();
    let weights = learn_weights(&games, &base);
    assert!(weights.win[0] > 0.3, "{:?}", weights.win);
}

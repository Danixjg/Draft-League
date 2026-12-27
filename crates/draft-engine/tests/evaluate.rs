//! The replay of past drafts that measures the suggestions.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::split::is_test;
use core_model::{ActionKind, GameRecord, SeriesId, Side};
use draft_engine::{evaluate, fit, learn_weights, Results, Weights};
use synth::*;

const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const C: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const BANS: [[&str; 5]; 2] = [
    ["Zed", "Zyra", "Zoe", "Zac", "Yasuo"],
    ["Yone", "Yorick", "Yuumi", "Zeri", "Ziggs"],
];

fn base() -> Champions {
    Champions::load_bundled().unwrap()
}

/// A series id that is, or isn't, held out.
fn series(n: usize, held_out: bool) -> String {
    (0..)
        .map(|i| format!("s{n}-{i}"))
        .find(|s| is_test(&SeriesId(s.clone())) == held_out)
        .unwrap()
}

fn play(id: &str, date: &str, teams: [&str; 2], picks: [[&str; 5]; 2]) -> GameRecord {
    let mut g = exact_game(id, 1, teams, picks, BANS, Some(Side::Blue));
    g.date = date.into();
    g
}

/// One held-out game on `date` after `earlier`, scored with the unfitted weights.
fn score_after(earlier: Vec<GameRecord>, date: &str, picks: [[&str; 5]; 2]) -> Results {
    let mut games = earlier;
    games.push(play(&series(99, true), date, ["X", "Y"], picks));
    evaluate(&games, &base(), Weights::default(), 1)
}

#[test]
fn a_draft_is_judged_by_earlier_series_only() {
    let first = score_after(vec![], "2026-01-10", [A, B]);
    // Nothing known: the first champion of the alphabet, which nobody picked.
    assert_eq!(first.all.picks_in_role.model.hits, 0);
    assert_eq!(first.all.picks_in_role.model.total, 10);

    let habit: Vec<_> = (0..20)
        .map(|n| play(&series(n, false), "2026-01-05", ["X", "Y"], [A, B]))
        .collect();
    let known = score_after(habit, "2026-01-10", [A, B]);
    assert_eq!(known.all.picks_in_role.model.hits, 10);
}

#[test]
fn old_match_data_does_not_have_the_last_weeks() {
    let series_of = |from: usize, date: &str, picks: [[&str; 5]; 2]| -> Vec<GameRecord> {
        (from..from + 20)
            .map(|n| play(&series(n, false), date, ["X", "Y"], picks))
            .collect()
    };
    // X and Y changed all their picks four days before the held-out game.
    let mut games = series_of(0, "2025-12-01", [A, B]);
    games.extend(series_of(
        20,
        "2026-01-06",
        [C, C.map(|c| if c == "Jax" { "KSante" } else { c })],
    ));
    let mut last = C;
    last[0] = "Gnar";
    let r = score_after(games, "2026-01-10", [C, last]);
    let hits = |s: &draft_engine::Scores| s.picks_in_role.model.hits;
    assert!(hits(&r.all) >= 5, "{}", hits(&r.all));
    assert!(hits(&r.week_old) <= 1, "{}", hits(&r.week_old));
    assert_eq!(hits(&r.month_old), hits(&r.week_old));
}

#[test]
fn it_is_compared_with_lists_anyone_could_make() {
    // Everybody plays Ahri mid; X's own mid always plays Syndra.
    let mut games = Vec::new();
    let mut x = A;
    x[2] = "Syndra";
    for n in 0..20 {
        games.push(play(&series(n, false), "2026-01-05", ["X", "Y"], [x, B]));
        for m in [1, 2] {
            let teams = ["V", "W"];
            games.push(play(
                &series(100 * m + n, false),
                "2026-01-05",
                teams,
                [A, B],
            ));
        }
    }
    let r = score_after(games, "2026-01-10", [x, B]).all.picks_in_role;
    assert_eq!(r.most_played.hits, 10);
    assert!(r.popular.hits < 10, "Ahri is more popular than Syndra");
}

#[test]
fn every_real_decision_counts_once_in_every_list() {
    let mut rng = Rng::new(2);
    let mut games = games(80, 4, &meta());
    let ids = test_series(20);
    games.extend(ids.iter().map(|s| game(s, 1, true, &meta(), &mut rng)));
    // A second game of a held-out series, and one that doesn't count.
    games.push(game(&ids[0], 2, true, &meta(), &mut rng));
    games.push(game(&ids[1], 2, false, &meta(), &mut rng));
    let r = evaluate(&games, &base(), Weights::default(), 5);
    assert_eq!((r.all.games, r.game1.games, r.later.games), (21, 20, 1));
    assert_eq!(r.this_year.games, 21);
    let real = |kind| {
        let held_out = games
            .iter()
            .filter(|g| g.game.valid && is_test(&g.game.series_id));
        held_out
            .flat_map(|g| &g.draft.actions)
            .filter(|a| a.kind == kind)
            .count()
    };
    let (bans, picks) = (real(ActionKind::Ban), real(ActionKind::Pick));
    for s in [&r.all, &r.week_old, &r.month_old] {
        for (c, all) in [(s.bans, bans), (s.picks, picks), (s.picks_in_role, picks)] {
            for list in [c.model, c.unknown_team, c.popular, c.most_played] {
                assert_eq!(list.total as usize, all);
            }
        }
    }
}

#[test]
fn the_weights_never_depend_on_held_out_series() {
    let mut rng = Rng::new(5);
    let training = games(120, 4, &meta());
    let mut all = training.clone();
    all.extend(
        test_series(20)
            .iter()
            .map(|s| game(s, 1, true, &meta(), &mut rng)),
    );
    let weights = learn_weights(&all, &base());
    assert_eq!(weights, learn_weights(&training, &base()));
    assert_ne!(weights, Weights::default());
    assert_eq!(learn_weights(&[], &base()), Weights::default());
}

#[test]
fn fitted_suggestions_beat_the_simple_lists_where_teams_have_habits() {
    let mut rng = Rng::new(8);
    // Three pairs of teams, each with its own five champions a side, against a background
    // of random drafts.
    let habits = [
        (["T0", "T1"], [A, B]),
        (["T2", "T3"], [B, C]),
        (["T4", "T5"], [C, A]),
    ];
    let mut all = Vec::new();
    for n in 0..150 {
        let id = series(n, n % 5 == 0);
        if n % 2 == 0 {
            let (teams, picks) = habits[n % 3];
            all.push(play(&id, "2026-01-05", teams, picks));
        } else {
            all.push(game(&id, 1, true, &meta(), &mut rng));
        }
    }
    let (_, report) = fit(&all, &base());
    let picks = report.results.all.picks;
    assert!(picks.model.rate() > picks.popular.rate(), "{picks:?}");
    assert!(picks.model.rate() > picks.unknown_team.rate(), "{picks:?}");
}

/// Best-of-threes in which each team keeps banning its own five, whatever others ban.
#[test]
fn it_learns_that_teams_repeat_their_bans_in_a_series() {
    let pool = [
        "Zed", "Zyra", "Zoe", "Zac", "Yasuo", "Yone", "Yorick", "Yuumi", "Zeri", "Ziggs",
    ];
    let more = [
        "Lux", "Lulu", "Leona", "Lucian", "Kled", "Kayn", "Kayle", "Katarina", "Karma", "Janna",
    ];
    let mut rng = Rng::new(3);
    let mut games = Vec::new();
    for n in 0..150 {
        let id = series(n, n % 5 == 0);
        let mut names: Vec<&str> = pool.iter().chain(&more).copied().collect();
        for i in (1..names.len()).rev() {
            names.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        let mut five = names.chunks(5).map(|x| <[&str; 5]>::try_from(x).unwrap());
        let (one, two) = (five.next().unwrap(), five.next().unwrap());
        for (number, picks) in [
            (1, [A, B]),
            (2, [C, ["KSante", "Taliyah", "Orianna", "Kaisa", "Alistar"]]),
        ] {
            // They change sides for the second game.
            let (teams, bans) = if number == 1 {
                (["X", "Y"], [one, two])
            } else {
                (["Y", "X"], [two, one])
            };
            let mut g = exact_game(&id, number, teams, picks, bans, None);
            g.date = "2026-01-05".into();
            games.push(g);
        }
    }
    let r = fit(&games, &base()).1.results;
    assert!(r.later.bans.model.rate() > 0.95, "{:?}", r.later.bans);
    assert!(r.game1.bans.model.rate() < 0.5, "{:?}", r.game1.bans);
}

/// Held-out series between X and Y, a day apart, with these picks in each of their games.
fn series_of(games: &[[[&str; 5]; 2]], winners: &[Side], n: usize) -> Vec<GameRecord> {
    let id = series(n, true);
    let game = |((picks, winner), number): ((&[[&str; 5]; 2], &Side), u8)| {
        let mut g = exact_game(&id, number, ["X", "Y"], *picks, BANS, Some(*winner));
        g.date = "2026-01-10".into();
        g
    };
    games.iter().zip(winners).zip(1u8..).map(game).collect()
}

#[test]
fn later_games_are_forecast_from_every_earlier_one() {
    let d = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];
    let habit = |n: usize| {
        let picks = if n.is_multiple_of(2) { [A, B] } else { [C, d] };
        play(&series(n, false), "2026-01-05", ["X", "Y"], picks)
    };
    let mut games: Vec<GameRecord> = (0..20).map(habit).collect();
    games.extend(series_of(&[[A, B], [C, d], [B, A]], &[Side::Blue; 3], 50));
    let r = evaluate(&games, &base(), Weights::default(), 1);
    // Three games before they start, two from one game earlier, one from two.
    let totals: Vec<u32> = r.next_games.iter().map(|c| c.model.total).collect();
    assert_eq!(totals, [30, 20, 10, 0]);
    // Right before game 2, with A and B locked, only their other champions are left.
    assert!(r.next_games[0].model.hits >= 10, "{:?}", r.next_games[0]);
    for c in &r.next_games {
        for list in [c.model, c.unknown_team, c.popular, c.most_played] {
            assert_eq!(list.total, c.model.total);
        }
    }
}

#[test]
fn the_favourite_of_each_decided_series_is_checked() {
    // X always beats Y.
    let mut games: Vec<GameRecord> = (0..20)
        .map(|n| play(&series(n, false), "2026-01-05", ["X", "Y"], [A, B]))
        .collect();
    games.extend(series_of(&[[A, B]; 2], &[Side::Blue; 2], 50));
    games.extend(series_of(
        &[[A, B]; 3],
        &[Side::Red, Side::Blue, Side::Red],
        51,
    ));
    // One game isn't a series, and one without a result has no winner.
    games.extend(series_of(&[[A, B]], &[Side::Blue], 52));
    let s = evaluate(&games, &base(), Weights::default(), 5).series;
    assert_eq!((s.favourite.hits, s.favourite.total), (1, 2));
    assert_eq!((s.better_record.hits, s.better_record.total), (1, 2));
    assert!(s.expected > 0.6 && s.expected < 1.0, "{}", s.expected);
}

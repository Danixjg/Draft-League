//! The replay that decides whether a known opponent moves the ranking.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::split::is_test;
use core_model::{GameRecord, Role, SeriesId, Side};
use draft_engine::{replay_cases, tune_opponent, DraftModel, HitRate, OpponentReport};
use synth::*;

const TEAMS: [&str; 6] = ["T0", "T1", "T2", "T3", "T4", "T5"];
const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const C: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const D: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];
const BANS: [[&str; 5]; 2] = [
    ["Zed", "Zyra", "Zoe", "Zac", "Yasuo"],
    ["Yone", "Yorick", "Yuumi", "Zeri", "Ziggs"],
];

fn play(series: &str, n: u8, teams: [&str; 2], picks: [[&str; 5]; 2]) -> GameRecord {
    exact_game(series, n, teams, picks, BANS, Some(Side::Blue))
}

fn mid_pool(p: &draft_engine::OpponentProfile) -> Vec<&str> {
    let mid = p
        .lineup()
        .iter()
        .find(|x| x.role == Some(Role::Mid))
        .unwrap();
    mid.champions
        .iter()
        .map(|e| e.champion.0.as_str())
        .collect()
}

#[test]
fn a_draft_knows_only_games_of_earlier_series() {
    let games = [
        play("s1", 1, ["X", "Y"], [A, B]),
        play("s2", 1, ["X", "Y"], [C, B]),
        play("s2", 2, ["Y", "X"], [D, A]),
        play("s3", 1, ["X", "Y"], [D, B]),
    ];
    let cases = replay_cases(&games, |g| g.game.series_id.0 == "s2");
    assert_eq!(cases.len(), 2);
    for (case, x) in cases.iter().zip([0, 1]) {
        let p = case.profiles[x].as_ref().unwrap();
        assert_eq!(mid_pool(p), vec!["Ahri"], "not s2 itself, not s3");
    }
    let first = replay_cases(&games, |g| g.game.series_id.0 == "s1");
    assert!(first[0].profiles.iter().all(Option::is_none));
}

#[test]
fn the_stranger_is_the_latest_earlier_team_not_in_this_game() {
    let games = [
        play("s1", 1, ["Z", "W"], [A, B]),
        play("s2", 1, ["X", "V"], [C, B]),
        play("s3", 1, ["X", "Y"], [D, B]),
    ];
    let cases = replay_cases(&games, |_| true);
    assert!(cases[0].stranger.is_none());
    assert_eq!(cases[2].stranger.as_ref().unwrap().team.0, "V");
}

#[test]
fn later_games_lock_both_teams_earlier_picks() {
    let mut invalid = play("s1", 3, ["X", "Y"], [D, C]);
    invalid.game.valid = false;
    let games = [
        play("s1", 1, ["X", "Y"], [A, B]),
        play("s1", 2, ["Y", "X"], [C, D]),
        invalid,
    ];
    let cases = replay_cases(&games, |_| true);
    assert_eq!(cases.len(), 2, "invalid games are not replayed");
    assert!(cases[0].locked.is_empty());
    assert_eq!(cases[1].locked, A.iter().chain(&B).map(|x| c(x)).collect());
}

#[derive(Clone, Copy, PartialEq)]
enum Habits {
    /// Each team keeps to its own two champions per role and its own five bans.
    Strong,
    /// The same, but in test series every team plays like another one.
    MisleadingInTestSeries,
    /// Everything is random.
    None,
}

/// 240 best-of-1 series between six teams, with 12 champions per role.
fn season(habits: Habits) -> Vec<GameRecord> {
    let ids: Vec<String> = Champions::load_bundled()
        .unwrap()
        .all()
        .map(|x| x.id.0.clone())
        .collect();
    let champ = |role: usize, i: usize| ids[role * 12 + i].as_str();
    let ban = |i: usize| ids[60 + i].as_str();
    let mut rng = Rng::new(5);
    (0..240)
        .map(|n| {
            let a = (rng.next() % 6) as usize;
            let b = (a + 1 + (rng.next() % 5) as usize) % 6;
            let mut taken = Vec::new();
            let mut draw = |team: usize, role: usize| loop {
                let i = if habits != Habits::None {
                    team * 2 + (rng.next() % 2) as usize
                } else {
                    (rng.next() % 12) as usize
                };
                if !taken.contains(&(role, i)) {
                    taken.push((role, i));
                    return champ(role, i);
                }
            };
            let id = format!("synth-{n}");
            let swap = habits == Habits::MisleadingInTestSeries && is_test(&SeriesId(id.clone()));
            let acts_as = [a, b].map(|t| if swap { (t + 3) % 6 } else { t });
            let picks = acts_as.map(|t| [0, 1, 2, 3, 4].map(|r| draw(t, r)));
            let mut banned = Vec::new();
            let mut draw_ban = |team: usize, k: usize| loop {
                let i = if habits != Habits::None {
                    team * 5 + k
                } else {
                    (rng.next() % 30) as usize
                };
                if !banned.contains(&i) {
                    banned.push(i);
                    return ban(i);
                }
            };
            let bans = acts_as.map(|t| [0, 1, 2, 3, 4].map(|k| draw_ban(t, k)));
            let teams = [TEAMS[a], TEAMS[b]];
            exact_game(&id, 1, teams, picks, bans, Some(Side::Blue))
        })
        .collect()
}

fn tuned(games: &[GameRecord]) -> (DraftModel, OpponentReport) {
    let champions = Champions::load_bundled().unwrap();
    let mut model = DraftModel::train(games, &champions);
    let report = tune_opponent(&mut model, games, &champions, 5);
    (model, report)
}

#[test]
fn strong_habits_enter_the_ranking() {
    let (model, r) = tuned(&season(Habits::Strong));
    assert!(model.weights.pool > 0.0 && model.weights.ban_habit > 0.0);
    assert_eq!(model.weights.pool, r.pool.weight);
    assert_eq!(model.weights.ban_habit, r.ban_habit.weight);
    let gain = |h: HitRate, before: HitRate| h.rate() - before.rate();
    assert!(
        gain(r.picks.game1.with, r.picks.game1.without) > 0.2,
        "{r:?}"
    );
    assert!(gain(r.likely_bans.game1.with, r.likely_bans.game1.without) > 0.2);
    assert!(gain(r.picks.game1.with, r.picks.game1.stranger) > 0.2);
    assert!(r.history.rate() > 0.9);
}

#[test]
fn the_test_series_can_only_veto_a_weight_never_choose_it() {
    let games = season(Habits::Strong);
    let training: Vec<GameRecord> = games
        .iter()
        .filter(|g| !is_test(&g.game.series_id))
        .cloned()
        .collect();
    let (all, without_test) = (tuned(&games).1, tuned(&training).1);
    assert_eq!(all.pool.candidate, without_test.pool.candidate);
    assert_eq!(all.pool.validation, without_test.pool.validation);
    assert_eq!(all.ban_habit.validation, without_test.ban_habit.validation);
    // Nothing to confirm the gain on: the ranking stays as it was.
    assert_eq!(
        (without_test.pool.weight, without_test.ban_habit.weight),
        (0.0, 0.0)
    );
}

#[test]
fn random_drafts_leave_the_ranking_alone() {
    let (model, r) = tuned(&season(Habits::None));
    assert_eq!(
        (model.weights.pool, model.weights.ban_habit),
        (0.0, 0.0),
        "{r:?}"
    );
}

#[test]
fn a_weight_that_does_not_gain_on_the_test_series_is_dropped() {
    let (model, r) = tuned(&season(Habits::MisleadingInTestSeries));
    assert!(r.pool.candidate > 0.0 && r.ban_habit.candidate > 0.0);
    assert_eq!((r.pool.weight, r.ban_habit.weight), (0.0, 0.0), "{r:?}");
    assert_eq!((model.weights.pool, model.weights.ban_habit), (0.0, 0.0));
}

#[test]
fn picks_of_locked_champions_are_counted() {
    let mut games = season(Habits::Strong);
    let id = (1000..)
        .map(|i| format!("synth-{i}"))
        .find(|s| is_test(&SeriesId(s.clone())))
        .unwrap();
    games.push(play(&id, 1, ["T0", "T1"], [A, B]));
    // Game 2 repeats one of game 1's champions.
    let repeat = ["Aatrox", "Viego", "Syndra", "Ezreal", "Rakan"];
    games.push(play(&id, 2, ["T0", "T1"], [repeat, D]));
    let (_, r) = tuned(&games);
    assert_eq!((r.locked_picks.hits, r.locked_picks.total), (1, 10));
    assert_eq!(r.picks.later.without.total, 10);
}

#[test]
fn without_games_nothing_is_tuned() {
    let (model, r) = tuned(&[]);
    assert_eq!(model.weights.pool, 0.0);
    assert_eq!(r, OpponentReport::default());
}

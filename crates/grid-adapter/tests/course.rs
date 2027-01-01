//! How a game went, on synthetic feeds (invented values, safe to commit).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use champions::Champions;
use common::*;
use core_model::Side::{self, *};
use core_model::Taken::{self, *};
use core_model::{Course, GameRecord};
use grid_adapter::{read_series, FeedReader};
use serde_json::{json, Value};
use std::io::Cursor;

/// The only game of a feed with `events`, then the final state.
fn record(mut events: Vec<Value>, end: u32) -> GameRecord {
    events.push(full_state(&[(G, true, end, Some(BLUE))], true));
    let champions = Champions::load_bundled().unwrap();
    let text = feed(events);
    let series = read_series(SERIES, FeedReader::new(Cursor::new(text)), &champions).unwrap();
    let games: Vec<_> = series.games().cloned().collect();
    assert_eq!(games.len(), 1);
    games[0].clone()
}

/// The events of a game won at `end`.
fn game(body: Vec<Value>, end: u32) -> Vec<Value> {
    let mut ev = vec![started_feed(), started_game(G)];
    ev.extend(body);
    ev.push(team_won(G, BLUE, end));
    ev
}

fn course(body: Vec<Value>, end: u32) -> Course {
    record(game(body, end), end).course
}

/// A partial state of the game at `clock`.
fn on(clock: u32) -> Value {
    json!({"seriesState": {"id": SERIES, "games": [{"id": G, "clock": {"currentSeconds": clock}}]}})
}

/// `actor` does `action` to `target` at `clock`.
fn did(clock: u32, actor: (&str, &str), action: &str, target: (&str, &str)) -> Value {
    let kind = format!("{}-{action}-{}", actor.0, target.0);
    event(&kind, actor, target, on(clock))
}

/// A player takes the monster `id`.
fn slain(clock: u32, who: &str, id: &str) -> Value {
    did(clock, ("player", who), "killed", ("ATierNPC", id))
}

fn death_times(c: &Course) -> Vec<u32> {
    c.deaths.iter().map(|d| d.t).collect()
}

const EVERY_TEN: [[u32; 2]; 5] = [
    [2500, 2500],
    [2500, 2500],
    [2600, 2500],
    [2600, 2500],
    [3000, 2900],
];

#[test]
fn gold_is_kept_every_ten_seconds() {
    let body = vec![
        gold(0, 2500, 2500),
        gold(12, 2600, 2500),
        gold(31, 3000, 2900),
    ];
    let c = course(body, 31);
    assert_eq!(c.gold(), EVERY_TEN);
    assert_eq!(c.length, 31);
}

#[test]
fn rounding_does_not_add_up() {
    let read: Vec<u32> = (0..100).map(|i| 2500 + 4 * i).collect();
    let body = (0..).zip(&read).map(|(i, &g)| gold(10 * i, g, g)).collect();
    let kept = course(body, 990).gold();
    assert_eq!(kept.len(), read.len());
    for (step, was) in kept.iter().zip(&read) {
        assert!(step[0].abs_diff(*was) <= 5, "{step:?} for {was}");
    }
}

#[test]
fn gold_that_is_taken_back_is_not_earned_twice() {
    let body = vec![
        gold(0, 2600, 2500),
        gold(10, 2550, 2500),
        gold(20, 2700, 2500),
    ];
    let blue: Vec<u32> = course(body, 20).gold().iter().map(|g| g[0]).collect();
    assert_eq!(blue, [2600, 2600, 2700]);
}

#[test]
fn a_wild_clock_changes_nothing() {
    let body = vec![
        gold(0, 2500, 2500),
        gold(12, 2600, 2500),
        gold(35_302_736, 9000, 9000),
        gold(31, 3000, 2900),
    ];
    let c = course(body, 31);
    assert_eq!(c.gold(), EVERY_TEN);
    assert_eq!(c.length, 31);
}

#[test]
fn a_clock_that_steps_back_writes_no_step_twice() {
    let body = vec![
        gold(0, 2500, 2500),
        kill(G, 48, "p-blue-0", "p-red-0"),
        gold(50, 2900, 2500),
        gold(30, 2900, 2600),
        kill(G, 32, "p-blue-0", "p-red-1"),
        gold(60, 3000, 2700),
    ];
    let c = course(body, 60);
    let mut kept = vec![[2500, 2500]; 5];
    kept.extend([[2900, 2600], [3000, 2700]]);
    assert_eq!(c.gold(), kept);
    assert_eq!(death_times(&c), [32, 48]);
}

#[test]
fn deaths_and_objectives_go_to_the_right_side() {
    let mut unlisted = kill(G, 130, "p-blue-0", "p-unlisted");
    unlisted["target"]["state"]["side"] = json!("red");
    let body = vec![
        kill(G, 100, "p-blue-0", "p-red-2"),
        did(110, ("game", G), "killed", ("player", "p-blue-4")),
        did(120, ("team", RED), "killed", ("player", "p-blue-3")),
        unlisted,
        slain(200, "p-blue-1", "baron"),
        with_side(slain(300, "p-red-1", "infernalDrake"), "red"),
        slain(400, "p-blue-1", "elderDragon"),
        slain(500, "p-red-1", "ruinousAtakhan"),
        slain(600, "p-blue-1", "riftHerald"),
        slain(610, "p-blue-1", "voidGrub1"),
        did(
            620,
            ("player", "p-blue-1"),
            "completed",
            ("achievement", "slayBaron"),
        ),
        did(
            700,
            ("team", RED),
            "destroyed",
            ("tower", "blue-turret-mid-1"),
        ),
        did(
            800,
            ("player", "p-blue-2"),
            "destroyed",
            ("fortifier", "red-inhibitor-mid"),
        ),
    ];
    let g = record(game(body, 900), 900);

    let died: Vec<(u32, Side, Option<&str>)> = g
        .course
        .deaths
        .iter()
        .map(|d| {
            let who = d
                .who
                .map(|i| g.participants[usize::from(i)].player.0.as_str());
            (d.t, d.side, who)
        })
        .collect();
    assert_eq!(
        died,
        [
            (100, Red, Some("p-red-2")),
            (110, Blue, Some("p-blue-4")),
            (120, Blue, Some("p-blue-3")),
            (130, Red, None),
        ]
    );
    let taken: Vec<(u32, Side, Taken)> = g
        .course
        .objectives
        .iter()
        .map(|o| (o.t, o.side, o.what))
        .collect();
    assert_eq!(
        taken,
        [
            (200, Blue, Baron),
            (300, Red, Dragon),
            (400, Blue, ElderDragon),
            (500, Red, Atakhan),
            (600, Blue, RiftHerald),
            (700, Red, Tower),
            (800, Blue, Inhibitor),
        ]
    );
}

#[test]
fn what_comes_after_the_win_is_left_out() {
    let mut ev = game(vec![gold(0, 2500, 2500), gold(90, 4000, 3000)], 100);
    ev.push(kill(G, 101, "p-blue-0", "p-red-0"));
    ev.push(slain(102, "p-blue-1", "baron"));
    ev.push(gold(110, 9000, 9000));
    let c = record(ev, 110).course;
    assert_eq!(c.length, 100);
    assert_eq!(c.gold().last(), Some(&[4000, 3000]));
    assert_eq!((c.deaths, c.objectives), (vec![], vec![]));
}

#[test]
fn a_rolled_back_game_leaves_nothing() {
    let earlier = |mut e: Value| {
        e["seriesState"]["games"][0]["id"] = json!("g0");
        e
    };
    let mut ev = vec![
        started_feed(),
        started_game("g0"),
        earlier(gold(0, 7000, 7000)),
        kill("g0", 40, "p-blue-0", "p-red-0"),
        rolled_back("g0"),
    ];
    ev.extend(game(vec![gold(0, 2500, 2500)], 10));
    let c = record(ev, 10).course;
    assert_eq!(c.gold(), [[2500, 2500], [2500, 2500]]);
    assert_eq!(c.deaths, []);
}

#[test]
fn a_game_without_gold_has_none() {
    let c = course(vec![kill(G, 40, "p-blue-0", "p-red-0")], 100);
    assert_eq!(c.earned, Vec::<[u16; 2]>::new());
    assert_eq!(death_times(&c), [40]);
}

#[test]
fn a_game_nobody_won_lasts_as_long_as_it_was_followed() {
    let ev = vec![started_feed(), started_game(G), gold(25, 2600, 2500)];
    let c = record(ev, 25).course;
    assert_eq!(c.length, 25);
    assert_eq!(c.gold().len(), 4);
}

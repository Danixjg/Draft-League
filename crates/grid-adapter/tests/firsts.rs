//! The first of each objective, on synthetic feeds (invented values, safe to commit).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use champions::Champions;
use common::*;
use core_model::ObjectiveKind::{self, *};
use core_model::Side::{self, *};
use grid_adapter::{read_series, FeedReader};
use serde_json::{json, Value};
use std::io::Cursor;

/// Kind, time and side of each first in the only game of `feed`.
fn read(feed: String) -> Vec<(ObjectiveKind, u32, Side)> {
    let champions = Champions::load_bundled().unwrap();
    let series = read_series(SERIES, FeedReader::new(Cursor::new(feed)), &champions).unwrap();
    let games: Vec<_> = series.games().collect();
    assert_eq!(games.len(), 1);
    games[0]
        .firsts
        .iter()
        .map(|f| (f.kind, f.t, f.side))
        .collect()
}

/// The events of a game won at `end`, then the final state.
fn game(body: Vec<Value>, end: u32) -> Vec<Value> {
    let mut ev = vec![started_feed(), started_game(G)];
    ev.extend(body);
    ev.push(team_won(G, BLUE, end));
    ev.push(full_state(&[(G, true, end, Some(BLUE))], true));
    ev
}

fn firsts(body: Vec<Value>, end: u32) -> Vec<(ObjectiveKind, u32, Side)> {
    read(feed(game(body, end)))
}

/// `who` takes the neutral objective `id`; GRID says which side they're on.
fn npc(clock: u32, id: &str, who: &str, side: &str) -> Value {
    let kind = "player-killed-ATierNPC";
    let e = event(kind, ("player", who), ("ATierNPC", id), on(clock));
    with_side(e, side)
}

fn tower(clock: u32, actor: (&str, &str), id: &str) -> Value {
    let kind = format!("{}-destroyed-tower", actor.0);
    event(&kind, actor, ("tower", id), on(clock))
}

fn tick(clock: u32) -> Value {
    let kind = "player-used-ability";
    event(kind, ("player", "p-blue-0"), ("ability", "q"), on(clock))
}

#[test]
fn each_kind_counts_once_with_who_took_it_and_when() {
    let body = vec![
        npc(90, "riftScuttlerTop", "p-red-1", "red"), // not a race worth tracking
        kill(G, 95, "p-blue-0", "p-red-2"),
        kill(G, 120, "p-red-0", "p-blue-2"),
        npc(310, "oceanDrake", "p-red-1", "red"),
        npc(480, "voidGrub2", "p-blue-1", "blue"),
        npc(481, "voidGrub1", "p-red-1", "red"),
        npc(620, "hextechDrake", "p-blue-1", "blue"),
        with_side(tower(840, ("team", RED), "blue-turret-mid-1"), "red"),
        npc(970, "riftHerald", "p-blue-1", "blue"),
        tick(1250), // real feeds never go quiet for 5 minutes
        npc(1500, "baron", "p-red-1", "red"),
        npc(1600, "elderDragon", "p-blue-1", "blue"),
    ];
    assert_eq!(
        firsts(body, 1900),
        [
            (FirstBlood, 95, Blue),
            (VoidGrubs, 480, Blue),
            (Dragon, 310, Red),
            (RiftHerald, 970, Blue),
            (Tower, 840, Red),
            (Baron, 1500, Red),
        ]
    );
}

#[test]
fn what_nobody_took_is_left_out() {
    assert_eq!(firsts(vec![], 1200), []);
}

#[test]
fn an_execution_is_not_first_blood() {
    let executed = |kind: &str, actor| event(kind, actor, ("player", "p-blue-4"), on(80));
    let body = vec![
        executed("team-killed-player", ("team", RED)),
        executed("game-killed-player", ("game", G)),
        kill(G, 130, "p-red-3", "p-blue-3"),
    ];
    assert_eq!(firsts(body, 1200), [(FirstBlood, 130, Red)]);
}

#[test]
fn without_a_side_the_taker_is_worked_out() {
    let by = |actor| firsts(vec![tower(200, actor, "blue-turret-bot-1")], 400);
    assert_eq!(by(("team", BLUE)), [(Tower, 200, Blue)], "their team");
    assert_eq!(by(("player", "p-red-2")), [(Tower, 200, Red)], "their team");
    let owner = "an unknown taker isn't the owner";
    assert_eq!(by(("team", "t-unknown")), [(Tower, 200, Red)], "{owner}");
}

#[test]
fn nothing_counts_after_the_win() {
    let mut ev = game(vec![], 1200);
    ev.insert(ev.len() - 1, npc(1201, "baron", "p-blue-1", "blue"));
    assert_eq!(read(feed(ev)), []);
}

#[test]
fn an_event_without_a_state_belongs_to_the_game_on() {
    let mut e = kill(G, 0, "p-blue-0", "p-red-0");
    e.as_object_mut().unwrap().remove("seriesState");
    assert_eq!(firsts(vec![tick(200), e], 900), [(FirstBlood, 200, Blue)]);
}

/// GRID sometimes sends a wild clock on one event, in an envelope stamped a year later.
#[test]
fn a_single_wild_clock_is_ignored_but_a_confirmed_jump_is_taken() {
    let wild = 35_302_736;
    let body = vec![
        tick(100),
        kill(G, wild, "p-blue-0", "p-red-2"),
        tick(110),
        tick(900), // a real gap in the feed: two envelopes agree
        npc(905, "oceanDrake", "p-red-1", "red"),
    ];
    let want = [(FirstBlood, 100, Blue), (Dragon, 905, Red)];
    assert_eq!(firsts(body, 960), want);
}

#[test]
fn a_wild_clock_repeated_in_one_envelope_is_still_ignored() {
    let mut ev = game(vec![tick(100)], 200);
    let end = ev.split_off(ev.len() - 2);
    let wild = || tick(35_302_736);
    let mut text = feed(ev);
    text += &envelope(999, vec![wild(), wild(), wild()]);
    text.push('\n');
    text += &feed(vec![npc(110, "cloudDrake", "p-blue-1", "blue")]);
    text += &feed(end);
    assert_eq!(read(text), [(Dragon, 110, Blue)]);
}

/// A partial state of the game at `clock`.
fn on(clock: u32) -> Value {
    json!({"seriesState": {"id": SERIES, "games": [{"id": G, "clock": {"currentSeconds": clock}}]}})
}

//! Role inference (spec 02 task 5) on synthetic evidence and feeds (invented values).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use champions::Champions;
use common::*;
use core_model::Role;
use grid_adapter::roles::{apart, assign, lane_distances, RoleEvidence};
use grid_adapter::{read_series, FeedReader};
use serde_json::{json, Value};
use std::io::Cursor;

/// Normalised map points on each lane (0..1 over a 15,000-unit map).
const TOP: (f64, f64) = (0.07, 0.6);
const MID: (f64, f64) = (0.5, 0.5);
const BOT: (f64, f64) = (0.6, 0.07);
const JUNGLE: (f64, f64) = (0.3, 0.55);

fn ev(at: (f64, f64), jungle: bool, support: bool, neutral: f64, minion: f64) -> RoleEvidence {
    let mut e = RoleEvidence::default();
    for _ in 0..20 {
        e.add_position(at.0 * 15000.0, at.1 * 15000.0);
    }
    if jungle {
        e.add_item("Scorchclaw Pup");
    }
    if support {
        e.add_item("World Atlas");
    }
    e.neutral_share = neutral;
    e.minion_share = minion;
    e
}

/// How far apart the five players are when they stand at `at` (normalised).
fn apart_at(at: [(f64, f64); 5]) -> [[f64; 5]; 5] {
    apart(&[at.map(|(x, y)| Some((x * 15000.0, y * 15000.0)))])
}

#[test]
fn lane_distances_are_small_on_the_lane() {
    let [top, mid, bot] = lane_distances(TOP.0 * 15000.0, TOP.1 * 15000.0);
    assert!(top < 0.01 && mid > 0.2 && bot > 0.4, "{top} {mid} {bot}");
    let [top, mid, bot] = lane_distances(MID.0 * 15000.0, MID.1 * 15000.0);
    assert!(mid < 0.01 && top > 0.3 && bot > 0.3);
    let [top, mid, bot] = lane_distances(BOT.0 * 15000.0, BOT.1 * 15000.0);
    assert!(bot < 0.01 && mid > 0.2 && top > 0.4);
}

#[test]
fn clear_evidence_gives_the_obvious_roles() {
    // Shuffled order: support, mid, jungle, top, bot.
    let at = [BOT, MID, JUNGLE, TOP, BOT];
    let team = [
        ev(at[0], false, true, 0.0, 0.05),
        ev(at[1], false, false, 0.05, 0.3),
        ev(at[2], true, false, 0.8, 0.05),
        ev(at[3], false, false, 0.05, 0.3),
        ev(at[4], false, false, 0.1, 0.3),
    ];
    let roles = assign(&team, &apart_at(at)).unwrap();
    assert_eq!(
        roles,
        [Role::Support, Role::Mid, Role::Jungle, Role::Top, Role::Bot]
    );
}

#[test]
fn without_items_jungle_comes_from_monsters_and_support_from_low_cs() {
    let at = [TOP, JUNGLE, MID, BOT, BOT];
    let team = [
        ev(at[0], false, false, 0.0, 0.3),
        ev(at[1], false, false, 0.9, 0.05),
        ev(at[2], false, false, 0.05, 0.3),
        ev(at[3], false, false, 0.05, 0.33),
        ev(at[4], false, false, 0.0, 0.02),
    ];
    let roles = assign(&team, &apart_at(at)).unwrap();
    assert_eq!(
        roles,
        [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support]
    );
}

#[test]
fn a_lane_swap_keeps_the_bot_laner_with_the_support() {
    // The duo starts in top lane and the top laner goes bot.
    let at = [BOT, JUNGLE, MID, TOP, TOP];
    let team = [
        ev(at[0], false, false, 0.0, 0.3),
        ev(at[1], true, false, 0.9, 0.05),
        ev(at[2], false, false, 0.05, 0.3),
        ev(at[3], false, false, 0.05, 0.33),
        ev(at[4], false, true, 0.0, 0.02),
    ];
    let roles = assign(&team, &apart_at(at)).unwrap();
    assert_eq!(
        roles,
        [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support]
    );
}

#[test]
fn only_teams_of_five_get_roles() {
    let two = [RoleEvidence::default(), RoleEvidence::default()];
    assert!(assign(&two, &[[0.25; 5]; 5]).is_none());
}

/// A game where every player stands on their lane from 2:00 to 8:00, the
/// junglers hold a pet and the supports a World Atlas.
fn role_feed() -> Vec<Value> {
    // Synthetic picks are Garen/Lee Sin/Lux/Jinx/Thresh: top, jungle, mid, bot, support.
    let blue_at = [TOP, JUNGLE, MID, BOT, BOT];
    // Red mirrors the map: (x, y) -> (1 - y, 1 - x) keeps each lane on itself.
    let red_at = blue_at.map(|(x, y)| (1.0 - y, 1.0 - x));
    let items = |i: usize| match i {
        1 => vec!["Gustwalker Hatchling"],
        4 => vec!["World Atlas"],
        _ => vec!["Doran's Blade"],
    };
    let players = |side: &str, at: [(f64, f64); 5]| -> Vec<Value> {
        (0..5)
            .map(|i| {
                json!({
                    "id": format!("p-{side}-{i}"),
                    "position": {"x": at[i].0 * 15000.0, "y": at[i].1 * 15000.0},
                    "inventory": {"items": items(i).iter().map(|n| json!({"id": n, "name": n})).collect::<Vec<_>>()},
                })
            })
            .collect()
    };
    let mut ev = vec![started_feed(), started_game("g1")];
    ev.extend(full_draft("g1"));
    for clock in [90, 150, 300, 450, 600] {
        let mut e = event(
            "player-purchased-item",
            ("player", "p-blue-0"),
            ("item", "x"),
            json!({}),
        );
        e["seriesState"] = json!({"id": SERIES, "games": [{
            "id": "g1", "clock": {"currentSeconds": clock},
            "teams": [
                {"id": BLUE, "players": players("blue", blue_at)},
                {"id": RED, "players": players("red", red_at)},
            ],
        }]});
        ev.push(e);
    }
    ev.push(team_won("g1", BLUE, 1800));
    ev.push(full_state(&[("g1", true, 1800, Some(BLUE))], true));
    ev
}

#[test]
fn participants_get_inferred_roles() {
    let champs = Champions::load_bundled().unwrap();
    let series = read_series(
        SERIES,
        FeedReader::new(Cursor::new(feed(role_feed()))),
        &champs,
    )
    .unwrap();
    let g = &series.sessions[0].games[0];
    let expected = [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support];
    for p in &g.participants {
        let i: usize = p.player.0.rsplit('-').next().unwrap().parse().unwrap();
        assert_eq!(p.role, Some(expected[i]), "{}", p.player.0);
    }
}

#[test]
fn an_unknown_champion_does_not_cost_the_team_its_roles() {
    let champs = Champions::load_bundled().unwrap();
    let read = |text: String| {
        let series = read_series(SERIES, FeedReader::new(Cursor::new(text)), &champs).unwrap();
        series.sessions[0].games[0].participants.clone()
    };
    let known = read(feed(role_feed()));
    // Blue's mid laner plays a champion that isn't in the list yet.
    let new = read(feed(role_feed()).replace("\"Lux\"", "\"Newchamp\""));
    let others: Vec<_> = known
        .into_iter()
        .filter(|p| p.player.0 != "p-blue-2")
        .collect();
    assert_eq!(others.len(), 9);
    assert_eq!(new, others, "the others play what they play with it known");
}

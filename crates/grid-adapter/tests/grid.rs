//! Checks against the real GRID data and the golden fixtures in
//! `.cache/fixtures/expected/` (licensed extracts, generated locally, never committed):
//!
//!     STL_DATA_DIR=../stl-hackathon-2026-grid-starter python tools/fixtures/make_expected.py
//!     cargo test --release -p grid-adapter --test grid -- --ignored
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::meta::Meta;
use core_model::{ObjectiveKind, SeriesId, Side, COURSE_STEP_S};
use grid_adapter::GridSource;
use serde_json::Value;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn source() -> GridSource {
    let dir = std::env::var_os("STL_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("../stl-hackathon-2026-grid-starter"));
    GridSource::new(dir).expect("GRID data (set STL_DATA_DIR)")
}

fn side(v: &Value) -> Option<Side> {
    match v.as_str()? {
        "Blue" => Some(Side::Blue),
        "Red" => Some(Side::Red),
        _ => None,
    }
}

#[test]
#[ignore = "needs GRID data and locally generated fixtures"]
fn matches_golden_fixtures() {
    let src = source();
    let dir = root().join(".cache/fixtures/expected");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("run tools/fixtures/make_expected.py first") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let fx: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let sid = fx["series_id"].as_str().unwrap();
        let ours = src.series(&SeriesId(sid.into())).unwrap();
        let sessions = fx["sessions"].as_array().unwrap();
        assert_eq!(ours.sessions.len(), sessions.len(), "{sid} sessions");
        for (s, fs) in ours.sessions.iter().zip(sessions) {
            assert_eq!(s.valid, fs["valid"].as_bool().unwrap(), "{sid} valid");
            let games = fs["games"].as_array().unwrap();
            assert_eq!(s.games.len(), games.len(), "{sid} games");
            for (g, fg) in s.games.iter().zip(games) {
                n += 1;
                let ctx = format!("{sid}/{}/{}", s.session, g.game.game_id);
                assert_eq!(g.game.game_id.0, fg["game_id"].as_str().unwrap(), "{ctx}");
                assert_eq!(
                    u64::from(g.game.game_number),
                    fg["game_number"].as_u64().unwrap()
                );
                assert_eq!(g.winner, side(&fg["winner_side"]), "{ctx} winner");
                let draft: Vec<(u64, Option<Side>, String, String, String)> = fg["draft"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| {
                        (
                            a["seq"].as_u64().unwrap(),
                            side(&a["side"]),
                            a["kind"].as_str().unwrap().to_string(),
                            a["team_id"].as_str().unwrap().to_string(),
                            a["champion"].as_str().unwrap_or_default().to_string(),
                        )
                    })
                    .collect();
                let mine: Vec<_> = g
                    .draft
                    .actions
                    .iter()
                    .map(|a| {
                        (
                            u64::from(a.seq),
                            Some(a.side),
                            format!("{:?}", a.kind),
                            a.team.as_ref().unwrap().0.clone(),
                            a.champion.0.clone(),
                        )
                    })
                    .collect();
                assert_eq!(mine, draft, "{ctx} draft");
                let first_blood = g
                    .firsts
                    .iter()
                    .find(|f| f.kind == ObjectiveKind::FirstBlood)
                    .map(|f| (u64::from(f.t), f.side));
                let kill = &fg["first_kills"][0];
                let expected_blood = kill["t"].as_u64().map(|t| {
                    let killer = kill["killer_id"].as_str().unwrap();
                    let by = g.participants.iter().find(|p| p.player.0 == killer);
                    (t, by.unwrap().side)
                });
                assert_eq!(first_blood, expected_blood, "{ctx} first blood");
                let mut expected: Vec<(String, String, String, String)> = fg["participants"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|p| p["champion"].is_string())
                    .map(|p| {
                        (
                            p["player_id"].as_str().unwrap().to_string(),
                            p["champion"].as_str().unwrap().to_string(),
                            format!("{:?}", side(&p["side"])),
                            p["team_id"].as_str().unwrap().to_string(),
                        )
                    })
                    .collect();
                let mut got: Vec<_> = g
                    .participants
                    .iter()
                    .map(|p| {
                        (
                            p.player.0.clone(),
                            p.champion.0.clone(),
                            format!("{:?}", Some(p.side)),
                            p.team.0.clone(),
                        )
                    })
                    .collect();
                expected.sort();
                got.sort();
                assert_eq!(got, expected, "{ctx} participants");
            }
        }
    }
    assert_eq!(n, 7, "fixture games");
}

#[test]
#[ignore = "needs GRID data"]
fn series_2885343_has_two_sessions_and_only_the_first_is_valid() {
    let s = source().series(&SeriesId("2885343".into())).unwrap();
    assert_eq!(s.sessions.len(), 2);
    assert!(s.sessions[0].valid);
    assert!(!s.sessions[1].valid);
    let first = &s.sessions[0].games;
    assert_eq!(first.len(), 2, "the 2-0");
    let winners: Vec<_> = first
        .iter()
        .map(|g| {
            let side = g.winner.unwrap();
            g.teams.iter().find(|t| t.2 == side).unwrap().0.clone()
        })
        .collect();
    assert_eq!(winners[0], winners[1], "same team won both");
}

#[test]
#[ignore = "needs GRID data; run with --release"]
fn full_corpus_parses_and_agrees_with_meta() {
    let start = Instant::now();
    let src = source();
    let meta = Meta::load(src.data_dir()).unwrap();
    let mut series = 0;
    let mut games = 0;
    let mut problems = Vec::new();
    let (mut no_draft, mut short_bans) = (0, 0);
    for e in &src.index().entries {
        let s = src.series(&e.series_id).unwrap();
        series += 1;
        games += s.games().count();
        problems.extend(meta.cross_check(&s, src.champions()));
        assert!(
            s.unresolved_champions.is_empty(),
            "{:?}",
            s.unresolved_champions
        );
        for g in s.games().filter(|g| g.winner.is_some()) {
            let picks = g
                .draft
                .actions
                .iter()
                .filter(|a| a.kind == core_model::ActionKind::Pick)
                .count();
            let bans = g.draft.actions.len() - picks;
            match (picks, bans) {
                (10, 10) => {}
                (0, 0) => no_draft += 1,
                (10, 8..=9) => short_bans += 1,
                other => panic!("{}: picks/bans {other:?}", g.game.game_id),
            }
        }
    }
    let elapsed = start.elapsed();
    assert_eq!(series, 745);
    assert_eq!(games, 1741);
    assert!(
        problems.is_empty(),
        "{} problems: {:#?}",
        problems.len(),
        &problems[..problems.len().min(20)]
    );
    // Measured, not assumed: 3 finished games have no draft events at all, and 18 have
    // 8–9 bans (skipped bans are recorded as missing events). Everything else is 10/10.
    assert_eq!((no_draft, short_bans), (3, 18));
    assert!(elapsed < Duration::from_secs(120), "took {elapsed:?}");
}

/// Pros almost never change role, so a player-game whose inferred role differs
/// from that player's most frequent one is (nearly always) an inference error.
#[test]
#[ignore = "needs GRID data; run with --release"]
fn inferred_roles_are_consistent_per_player() {
    use core_model::Role;
    use std::collections::HashMap;
    const ROLES: [Role; 5] = [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support];
    let src = source();
    let mut by_player: HashMap<String, Vec<(Role, String)>> = HashMap::new();
    for e in &src.index().entries {
        let s = src.series(&e.series_id).unwrap();
        for session in &s.sessions {
            for g in &session.games {
                for side in [Side::Blue, Side::Red] {
                    let team: Vec<_> = g.participants.iter().filter(|p| p.side == side).collect();
                    if team.len() != 5 {
                        continue;
                    }
                    let mut roles: Vec<Role> = team.iter().map(|p| p.role.unwrap()).collect();
                    roles.sort_by_key(|r| ROLES.iter().position(|x| x == r));
                    assert_eq!(roles, ROLES, "{} {side:?}", g.game.game_id);
                    for p in team {
                        by_player.entry(p.player.0.clone()).or_default().push((
                            p.role.unwrap(),
                            format!("{} {} {}", g.game.game_id, p.name, p.champion.0),
                        ));
                    }
                }
            }
        }
    }
    let mut confusion: HashMap<(Role, Role), usize> = HashMap::new();
    let (mut total, mut off) = (0usize, 0usize);
    let mut examples = Vec::new();
    for games in by_player.values() {
        let main = ROLES
            .iter()
            .max_by_key(|r| games.iter().filter(|g| g.0 == **r).count())
            .copied()
            .unwrap();
        for (role, what) in games {
            total += 1;
            if *role != main {
                off += 1;
                *confusion.entry((main, *role)).or_default() += 1;
                if examples.len() < 15 {
                    examples.push(format!("{what}: main {main:?}, got {role:?}"));
                }
            }
        }
    }
    let mut c: Vec<_> = confusion.into_iter().collect();
    c.sort_by_key(|x| std::cmp::Reverse(x.1));
    eprintln!(
        "player-games {total}, off main role {off} ({:.2} %)\n\
         confusions (main -> inferred): {c:?}\n{}",
        100.0 * off as f64 / total as f64,
        examples.join("\n")
    );
    assert!(off as f64 / total as f64 <= 0.01, "{off} of {total}");
}

/// `.cache/fixtures/roles.json`: roles of the fixture players, labelled by hand
/// (by in-game name; GRID-derived, so local only).
#[test]
#[ignore = "needs GRID data and the local hand labels"]
fn fixture_roles_match_hand_labels() {
    let src = source();
    let labels: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join(".cache/fixtures/roles.json"))
            .expect("write .cache/fixtures/roles.json"),
    )
    .unwrap();
    let mut checked = 0;
    for sid in ["2754536", "2885343", "2980509"] {
        let s = src.series(&SeriesId(sid.into())).unwrap();
        for g in s.games() {
            for p in &g.participants {
                let want = labels[&p.name]
                    .as_str()
                    .unwrap_or_else(|| panic!("label {}", p.name));
                assert_eq!(
                    format!("{:?}", p.role.unwrap()),
                    want,
                    "{sid} {} {} ({})",
                    g.game.game_id,
                    p.name,
                    p.champion
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 60, "six games with champions");
}

/// Series 2877305 rolls its first game back (`series-!started-game`, then every
/// draft action undone) and replays it under a new id.
#[test]
#[ignore = "needs GRID data"]
fn rolled_back_game_2877305_is_dropped() {
    let s = source().series(&SeriesId("2877305".into())).unwrap();
    let ids: Vec<&str> = s.games().map(|g| g.game.game_id.0.as_str()).collect();
    assert!(
        !ids.contains(&"43f99b78-de6d-463b-bcc4-83a4f9408902"),
        "{ids:?}"
    );
    let first = s.games().next().unwrap();
    assert_eq!(first.game.game_number, 1);
    assert_eq!(first.draft.actions.len(), 20);
}

#[test]
#[ignore = "needs GRID data; run with --release"]
fn every_finished_game_has_its_course() {
    let games = source().games(4, &|_, _| {}).unwrap();
    let (mut n, mut deaths, mut objectives) = (0, 0, 0);
    for g in games.iter().filter(|g| g.game.valid && g.winner.is_some()) {
        let c = &g.course;
        let steps = c.length.div_ceil(COURSE_STEP_S) as usize + 1;
        assert!(
            c.length > 0 && c.earned.len().abs_diff(steps) <= 1,
            "{}: {} steps of gold for {} s",
            g.game.game_id,
            c.earned.len(),
            c.length
        );
        // A feed whose gold stopped early would still have every step, all at the last value.
        let gold = c.gold();
        let earlier = gold[(c.length.saturating_sub(60) / COURSE_STEP_S) as usize];
        let end = gold[gold.len() - 1];
        assert!(
            end[0] + end[1] > earlier[0] + earlier[1],
            "{}: no gold in the last minute",
            g.game.game_id
        );
        n += 1;
        deaths += c.deaths.len();
        objectives += c.objectives.len();
    }
    let per_game = |total: usize| total as f64 / f64::from(n);
    let (deaths, objectives) = (per_game(deaths), per_game(objectives));
    println!("{n} games, {deaths:.1} deaths and {objectives:.1} objectives per game");
    assert!((25.0..=31.0).contains(&deaths), "{deaths}");
    assert!((17.0..=25.0).contains(&objectives), "{objectives}");
}

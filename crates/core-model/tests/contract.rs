//! Contract tests for the shared types. Every other crate builds on these,
//! so a failure here means the contract changed.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use core_model::*;
use serde::{de::DeserializeOwned, Serialize};
use std::fmt::Debug;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let json = serde_json::to_string(value).expect("serialize");
    let back: T = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(&back, value, "round trip changed the value: {json}");
}

fn game_ref() -> GameRef {
    GameRef {
        series_id: SeriesId("3000378".into()),
        game_id: GameId("g-1".into()),
        game_number: 1,
        session: 1,
        valid: true,
    }
}

#[test]
fn ids_and_enums_round_trip() {
    round_trip(&SeriesId("2754338".into()));
    round_trip(&GameId("g".into()));
    round_trip(&TeamId("52747".into()));
    round_trip(&PlayerId("p".into()));
    round_trip(&ChampionId("MonkeyKing".into()));
    for side in [Side::Blue, Side::Red] {
        round_trip(&side);
    }
    for role in [Role::Top, Role::Jungle, Role::Mid, Role::Bot, Role::Support] {
        round_trip(&role);
    }
}

#[test]
fn ids_serialize_as_plain_values() {
    // Newtypes must stay transparent so JSON (and the TypeScript side) sees strings.
    assert_eq!(
        serde_json::to_string(&SeriesId("1".into())).unwrap(),
        "\"1\""
    );
}

#[test]
fn draft_round_trips() {
    let draft = Draft {
        actions: vec![
            DraftAction {
                seq: 0,
                side: Side::Blue,
                kind: ActionKind::Ban,
                champion: ChampionId("Rumble".into()),
                team: Some(TeamId("t1".into())),
            },
            DraftAction {
                seq: 1,
                side: Side::Red,
                kind: ActionKind::Pick,
                champion: ChampionId("KSante".into()),
                team: None,
            },
        ],
    };
    round_trip(&draft);
}

#[test]
fn game_record_round_trips() {
    let record = GameRecord {
        game: game_ref(),
        event: "LCS - Split 3 2026".into(),
        date: "2026-10-03".into(),
        patch: Some("16.17".into()),
        teams: [
            (TeamId("lyon".into()), "LYON".into(), Side::Blue),
            (TeamId("c9".into()), "Cloud9 Kia".into(), Side::Red),
        ],
        draft: Draft { actions: vec![] },
        participants: vec![Participant {
            player: PlayerId("thanatos".into()),
            name: "Thanatos".into(),
            team: TeamId("c9".into()),
            side: Side::Red,
            champion: ChampionId("KSante".into()),
            role: Some(Role::Top),
        }],
        winner: Some(Side::Red),
        firsts: vec![FirstObjective {
            kind: ObjectiveKind::Dragon,
            t: 369,
            side: Side::Red,
        }],
        course: Course {
            length: 1_934,
            earned: vec![[250, 250], [40, 31]],
            deaths: vec![Death {
                t: 201,
                side: Side::Red,
                who: Some(0),
            }],
            objectives: vec![Objective {
                t: 369,
                side: Side::Red,
                what: Taken::Dragon,
            }],
        },
    };
    round_trip(&record);
}

#[test]
fn gold_adds_up_what_was_earned() {
    let course = Course {
        earned: vec![[250, 250], [0, 0], [40, 31]],
        ..Course::default()
    };
    assert_eq!(course.gold(), [[2500, 2500], [2500, 2500], [2900, 2810]]);
    assert!(Course::default().gold().is_empty());
}

#[test]
fn split_golden_values() {
    // Golden values computed independently (Python FNV-1a 64) — must never change.
    let cases = [
        ("2754338", false),
        ("2885343", false),
        ("3000378", true),
        ("2748702", false),
        ("2781239", false),
    ];
    for (id, expected) in cases {
        assert_eq!(
            split::is_test(&SeriesId(id.into())),
            expected,
            "series {id}"
        );
    }
    assert_eq!(split::fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(split::fnv1a64(b"3000378"), 0x8091_5ff9_2b62_15b0);
}

#[test]
fn split_is_about_twenty_percent_on_synthetic_ids() {
    let test = (2_700_000..2_710_000)
        .filter(|n: &u32| split::is_test(&SeriesId(n.to_string())))
        .count();
    let share = test as f64 / 10_000.0;
    assert!((0.17..=0.23).contains(&share), "share was {share}");
}

/// Real series: needs the data repo. `STL_DATA_DIR=... cargo test -- --ignored`
#[test]
#[ignore = "needs STL_DATA_DIR"]
fn split_is_about_twenty_percent_on_real_series() {
    // Same rule as `champions::stl_data_dir`: relative to the workspace root, default sibling clone.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = match std::env::var_os("STL_DATA_DIR").filter(|v| !v.is_empty()) {
        Some(d) => root.join(d), // `join` keeps an absolute path as is
        None => root.join("../stl-hackathon-2026-grid-starter"),
    };
    let mut reader = csv::Reader::from_path(dir.join("lol").join("series.csv"))
        .expect("series.csv (clone the data repo or set STL_DATA_DIR)");
    let ids: Vec<String> = reader
        .records()
        .map(|r| r.expect("row")[0].to_string())
        .collect();
    assert_eq!(ids.len(), 745);
    let test = ids
        .iter()
        .filter(|id| split::is_test(&SeriesId((*id).clone())))
        .count();
    assert_eq!(test, 152, "the split changed");
}

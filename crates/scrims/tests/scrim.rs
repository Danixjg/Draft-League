//! One saved game: its text and its checks. Everything here is invented.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use core_model::{ActionKind, ChampionId, Role, Side};
use scrims::{format_of, from_text, to_text, DecidedBy, Entry, Played, Scrim, Taken, FORMAT};

fn champion(name: &str) -> ChampionId {
    ChampionId(name.into())
}

/// Game 2 of a block: we are "Team Y" on red and drafted first, and blue let its last
/// ban of the first round go.
fn scrim() -> Scrim {
    use ActionKind::{Ban, Pick};
    use Side::{Blue, Red};
    let draft = [
        (Red, Ban, Some("Azir")),
        (Blue, Ban, Some("Corki")),
        (Red, Ban, Some("Draven")),
        (Blue, Ban, Some("Ekko")),
        (Red, Ban, Some("Fiora")),
        (Blue, Ban, None),
        (Red, Pick, Some("Gnar")),
        (Blue, Pick, Some("Jax")),
        (Blue, Pick, Some("Lee Sin")),
        (Red, Pick, Some("Vi")),
        (Red, Pick, Some("Locke")),
        (Blue, Pick, Some("Ahri")),
        (Blue, Ban, Some("Heimerdinger")),
        (Red, Ban, Some("Irelia")),
        (Blue, Ban, Some("Janna")),
        (Red, Ban, Some("Karma")),
        (Blue, Pick, Some("Jinx")),
        (Red, Pick, Some("Ashe")),
        (Red, Pick, Some("Neeko")),
        (Blue, Pick, Some("Lulu")),
    ];
    let ours = [
        (Role::Top, "Gnar", "Player A"),
        (Role::Jungle, "Vi", "Player B"),
        (Role::Mid, "Locke", "Player C"),
        (Role::Bot, "Ashe", "Player D"),
        (Role::Support, "Neeko", "Player E"),
    ];
    let theirs = [
        (Role::Top, "Jax"),
        (Role::Jungle, "Lee Sin"),
        (Role::Mid, "Ahri"),
        (Role::Bot, "Jinx"),
        (Role::Support, "Lulu"),
    ];
    let played = |side, role, name, player: Option<&str>| Played {
        side,
        role,
        champion: champion(name),
        player: player.map(String::from),
    };
    Scrim {
        format: format_of(None),
        id: scrims::id("b1", 2),
        block: "b1".into(),
        game: 2,
        date: "2026-12-29".into(),
        patch: Some("16.24".into()),
        us: "Team Y".into(),
        them: "Team X".into(),
        our_side: Red,
        draft: draft
            .into_iter()
            .map(|(side, kind, name)| Taken {
                side,
                kind,
                champion: name.map(champion),
            })
            .collect(),
        picks: ours
            .into_iter()
            .map(|(role, name, player)| played(Red, role, name, Some(player)))
            .chain(
                theirs
                    .into_iter()
                    .map(|(role, name)| played(Blue, role, name, None)),
            )
            .collect(),
        we_won: Some(true),
        decided_by: None,
        note: "Invented".into(),
        log: vec![Entry {
            by: "Coach A".into(),
            at: "2026-12-29T18:42:00.000Z".into(),
        }],
    }
}

/// Our pick in a role.
fn ours(s: &mut Scrim, role: Role) -> &mut Played {
    s.picks
        .iter_mut()
        .find(|p| p.side == Side::Red && p.role == role)
        .unwrap()
}

#[test]
fn a_game_reads_back_the_same() {
    let s = scrim();
    assert_eq!(from_text(&to_text(&s).unwrap()).unwrap(), s);
    assert_eq!(s.file_name(), "2026-12-29-b1-2.scrim.json");
    assert_eq!(s.state().unwrap().first, Side::Red);
}

#[test]
fn a_newer_file_says_so_whatever_else_is_in_it() {
    let text = format!(r#"{{"format":{},"kind":"something new"}}"#, FORMAT + 1);
    let e = from_text(&text).unwrap_err();
    assert_eq!(e.to_string(), "it was saved by a newer version of this app");
}

#[test]
fn what_decided_a_game_is_kept_with_the_next_format_number() {
    let mut game = scrim();
    game.decided_by = Some(DecidedBy::EarlyGame);
    game.format = format_of(game.decided_by);
    assert_eq!(game.format, 2);
    let text = to_text(&game).unwrap();
    assert!(text.contains(r#""decided_by": "EarlyGame""#), "{text}");
    assert_eq!(from_text(&text).unwrap(), game);
}

#[test]
fn a_game_without_it_is_written_as_before() {
    let game = scrim();
    assert_eq!(game.format, 1);
    let text = to_text(&game).unwrap();
    assert!(!text.contains("decided_by"), "{text}");
    assert_eq!(from_text(&text).unwrap().decided_by, None);
}

#[test]
fn a_champion_this_app_does_not_know_is_kept() {
    let text = to_text(&scrim()).unwrap().replace("Gnar", "Brandnew");
    assert!(from_text(&text).is_ok());
}

#[test]
fn what_is_wrong_with_a_game_is_said_plainly() {
    type Change = fn(&mut Scrim);
    let rows: [(Change, &str); 10] = [
        (
            |s| s.them = "  ".into(),
            "it doesn't say who the scrim was against",
        ),
        (
            |s| s.date = "29.12.2026".into(),
            "the date must look like 2026-12-29",
        ),
        (
            |s| {
                s.draft.pop();
            },
            "its draft isn't finished",
        ),
        (
            |s| s.draft[1].champion = s.draft[0].champion.clone(),
            "its draft breaks the rules: Azir is already picked, banned or locked",
        ),
        (
            |s| s.draft[6].champion = None,
            "its draft breaks the rules: a pick needs a champion",
        ),
        (
            |s| ours(s, Role::Bot).role = Role::Mid,
            "each team needs its five picks, one in each role",
        ),
        (
            |s| ours(s, Role::Bot).champion = champion("Zed"),
            "each team needs its five picks, one in each role",
        ),
        (
            |s| ours(s, Role::Mid).player = Some(" ".into()),
            "it doesn't say who played Mid",
        ),
        (|s| s.log.clear(), "it doesn't say who entered it"),
        (
            |s| s.log[0].by = " ".into(),
            "it doesn't say who entered it",
        ),
    ];
    for (change, text) in rows {
        let mut s = scrim();
        change(&mut s);
        assert_eq!(to_text(&s).unwrap_err().to_string(), text);
    }
    let broken = from_text("{broken").unwrap_err().to_string();
    assert!(broken.starts_with("it can't be read ("), "{broken}");
}

/// Ids say nothing about the time: blocks get them at random.
#[test]
fn games_of_one_day_are_in_the_order_they_were_entered() {
    let game = |block: &str, number: u8, date: &str, at: &str| {
        let mut s = scrim();
        s.block = block.into();
        s.game = number;
        s.date = date.into();
        s.log[0].at = at.into();
        s
    };
    let day = "2026-12-29";
    let morning = game("b", 1, day, "2026-12-29T10:00:00.000Z");
    let mut evening = game("a", 1, day, "2026-12-29T18:00:00.000Z");
    assert!(evening.age() > morning.age());
    // A later change doesn't move a game.
    let mut corrected = morning.clone();
    corrected.log.push(Entry {
        by: "Analyst B".into(),
        at: "2026-12-30T09:00:00.000Z".into(),
    });
    assert!(evening.age() > corrected.age());
    // The day counts first, however late it was entered.
    let earlier_day = game("c", 1, "2026-12-28", "2026-12-30T09:00:00.000Z");
    assert!(morning.age() > earlier_day.age());
    // Entered together: by block, then game.
    evening.log[0].at = morning.log[0].at.clone();
    assert!(morning.age() > evening.age());
    let second = game("b", 2, day, "2026-12-29T10:00:00.000Z");
    assert!(second.age() > morning.age());
}

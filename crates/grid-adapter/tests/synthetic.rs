//! Behaviour on synthetic feeds (invented values, safe to commit).
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use champions::Champions;
use common::*;
use core_model::{ActionKind, Side};
use grid_adapter::{read_series, FeedReader, SeriesIndex};
use serde_json::json;
use std::io::Cursor;

fn champs() -> Champions {
    Champions::load_bundled().unwrap()
}

fn one_game_feed() -> Vec<serde_json::Value> {
    let mut ev = vec![started_feed(), started_game("g1")];
    ev.extend(full_draft("g1"));
    ev.push(kill("g1", 200, "p-red-1", "p-blue-0"));
    ev.push(team_won("g1", BLUE, 1800));
    ev.push(full_state(&[("g1", true, 1800, Some(BLUE))], true));
    ev
}

#[test]
fn reader_splits_feed_sessions_at_grid_started_feed() {
    let mut ev = one_game_feed();
    ev.push(started_feed());
    ev.push(started_game("g2"));
    let text = feed(ev);
    let sessions: Vec<u8> = FeedReader::new(Cursor::new(text))
        .map(|r| r.unwrap().0)
        .collect();
    assert_eq!(sessions.first(), Some(&1));
    assert_eq!(sessions.last(), Some(&2));
    assert_eq!(sessions.iter().filter(|&&s| s == 2).count(), 2);
}

#[test]
fn reader_reports_bad_json_with_its_line() {
    let text = format!("{}\nnot json\n", envelope(1, vec![started_feed()]));
    let results: Vec<_> = FeedReader::new(Cursor::new(text)).collect();
    assert!(results[0].is_ok());
    let err = results[1].as_ref().unwrap_err().to_string();
    assert!(err.contains("line 2"), "{err}");
}

#[test]
fn events_satisfy_the_type_invariant() {
    let text = feed(one_game_feed());
    for r in FeedReader::new(Cursor::new(text)) {
        for e in r.unwrap().1.events {
            assert!(e.invariant_holds(), "{}", e.kind);
        }
    }
}

#[test]
fn draft_becomes_twenty_ordered_actions() {
    let text = feed(one_game_feed());
    let series = read_series(SERIES, FeedReader::new(Cursor::new(text)), &champs()).unwrap();
    assert_eq!(series.sessions.len(), 1);
    let g = &series.sessions[0].games[0];
    assert_eq!(g.draft.actions.len(), 20);
    let seqs: Vec<u8> = g.draft.actions.iter().map(|a| a.seq).collect();
    assert_eq!(seqs, (0..20).collect::<Vec<u8>>());
    let first = &g.draft.actions[0];
    assert_eq!(
        (first.side, first.kind, first.champion.0.as_str()),
        (Side::Blue, ActionKind::Ban, "Aatrox")
    );
    assert_eq!(first.team.as_ref().unwrap().0, BLUE);
    // Pick 2 for red is "Vi"; "Lee Sin" resolves to Data Dragon id "LeeSin".
    assert_eq!(g.draft.actions[8].champion.0, "Vi");
    assert_eq!(g.draft.actions[9].champion.0, "LeeSin");
    assert_eq!(g.draft.actions[19].side, Side::Red);
}

#[test]
fn game_record_has_winner_teams_and_participants() {
    let text = feed(one_game_feed());
    let series = read_series(SERIES, FeedReader::new(Cursor::new(text)), &champs()).unwrap();
    let s = &series.sessions[0];
    assert!(s.valid);
    let g = &s.games[0];
    assert_eq!(g.game.series_id.0, SERIES);
    assert_eq!(g.game.game_id.0, "g1");
    assert_eq!(g.game.game_number, 1);
    assert_eq!(g.game.session, 1);
    assert!(g.game.valid);
    assert_eq!(g.winner, Some(Side::Blue));
    assert_eq!(g.patch.as_deref(), Some("99.1"));
    let blue = g.teams.iter().find(|t| t.2 == Side::Blue).unwrap();
    assert_eq!((blue.0 .0.as_str(), blue.1.as_str()), (BLUE, "Team blue"));
    assert_eq!(g.participants.len(), 10);
    let p = g
        .participants
        .iter()
        .find(|p| p.player.0 == "p-blue-1")
        .unwrap();
    assert_eq!(
        (p.champion.0.as_str(), p.side, p.team.0.as_str()),
        ("LeeSin", Side::Blue, BLUE)
    );
    assert_eq!(p.name, "Playerblue1");
}

#[test]
fn rolled_back_game_is_dropped() {
    let mut ev = vec![started_feed(), started_game("g0")];
    ev.extend(full_draft("g0").into_iter().take(3));
    ev.push(rolled_back("g0"));
    ev.push(started_game("g1"));
    ev.extend(full_draft("g1"));
    ev.push(team_won("g1", RED, 1500));
    ev.push(full_state(
        &[("g0", false, 0, None), ("g1", true, 1500, Some(RED))],
        true,
    ));
    let series = read_series(SERIES, FeedReader::new(Cursor::new(feed(ev))), &champs()).unwrap();
    let games = &series.sessions[0].games;
    assert_eq!(games.len(), 1);
    assert_eq!(games[0].game.game_id.0, "g1");
    assert_eq!(games[0].game.game_number, 1);
    assert_eq!(games[0].draft.actions.len(), 20);
    assert_eq!(games[0].winner, Some(Side::Red));
}

#[test]
fn undone_draft_actions_are_removed() {
    let undo = |pick: bool, team: &str, champ: &str| {
        let mut e = draft_action("g1", team, pick, champ);
        let kind = if pick {
            "team-!picked-character"
        } else {
            "team-!banned-character"
        };
        e["type"] = json!(kind);
        e["action"] = json!(if pick { "!picked" } else { "!banned" });
        e
    };
    // The draft comes before `series-started-game`.
    let mut ev = vec![started_feed()];
    let draft = full_draft("g1");
    ev.extend(draft[..7].iter().cloned()); // ... first blue pick: Garen
    ev.push(draft_action("g1", RED, true, "Teemo")); // a misclick
    ev.push(undo(true, RED, "Teemo"));
    ev.push(draft_action("g1", BLUE, false, "Zoe")); // a ban put back
    ev.push(undo(false, BLUE, "Zoe"));
    ev.extend(draft[7..].iter().cloned());
    ev.push(started_game("g1"));
    // A rollback of the next game that GRID files under this one: ignored.
    ev.push(undo(false, RED, "Ahri"));
    ev.push(team_won("g1", BLUE, 1800));
    ev.push(full_state(&[("g1", true, 1800, Some(BLUE))], true));
    let series = read_series(SERIES, FeedReader::new(Cursor::new(feed(ev))), &champs()).unwrap();
    let g = &series.sessions[0].games[0];
    let champs: Vec<&str> = g
        .draft
        .actions
        .iter()
        .map(|a| a.champion.0.as_str())
        .collect();
    assert_eq!(g.draft.actions.len(), 20, "{champs:?}");
    assert!(!champs.contains(&"Teemo") && !champs.contains(&"Zoe"));
    let seqs: Vec<u8> = g.draft.actions.iter().map(|a| a.seq).collect();
    assert_eq!(seqs, (0..20).collect::<Vec<u8>>());
    assert_eq!(g.draft.actions[7].champion.0, "Darius");
}

#[test]
fn second_session_is_separate_and_keeps_its_own_valid_flag() {
    let mut ev = one_game_feed();
    ev.push(started_feed());
    ev.push(started_game("g2"));
    ev.extend(full_draft("g2").into_iter().take(1));
    ev.push(full_state(&[("g2", false, 30, None)], false));
    let series = read_series(SERIES, FeedReader::new(Cursor::new(feed(ev))), &champs()).unwrap();
    assert_eq!(series.sessions.len(), 2);
    assert!(series.sessions[0].valid);
    assert!(!series.sessions[1].valid);
    let g2 = &series.sessions[1].games[0];
    assert_eq!((g2.game.session, g2.game.valid), (2, false));
    assert_eq!(g2.winner, None);
    assert_eq!(g2.draft.actions.len(), 1);
}

#[test]
fn an_unknown_champion_is_reported_with_the_number_of_games_it_was_in() {
    let mut ev = vec![started_feed()];
    for game in ["g1", "g2"] {
        ev.push(started_game(game));
        ev.push(draft_action(game, BLUE, true, "Lux"));
    }
    ev.push(draft_action("g2", RED, false, "Otherchamp"));
    ev.push(full_state(
        &[("g1", true, 100, Some(BLUE)), ("g2", true, 100, Some(RED))],
        true,
    ));
    // Blue's mid now plays Newchamp in both games. Each names it in the draft and in the
    // line-up, and still counts once.
    let text = feed(ev).replace("\"Lux\"", "\"Newchamp\"");
    let series = read_series(SERIES, FeedReader::new(Cursor::new(text)), &champs()).unwrap();
    for g in series.games() {
        assert!(g.draft.actions.is_empty(), "left out");
        assert_eq!(g.participants.len(), 9);
    }
    let unknown: Vec<_> = series.unresolved_champions.into_iter().collect();
    assert_eq!(unknown, [("Newchamp".into(), 2), ("Otherchamp".into(), 1)]);
}

#[test]
fn series_index_parses_csv() {
    let csv = "series_id,event,stage,scheduled_start,teams,file\n\
               9000001,Some Cup,Groups,2030-01-01T00:00:00Z,A vs B,lol/events_9000001_grid.jsonl.zst\n";
    let idx = SeriesIndex::from_reader(csv.as_bytes()).unwrap();
    assert_eq!(idx.entries.len(), 1);
    let e = &idx.entries[0];
    assert_eq!(e.series_id.0, "9000001");
    assert_eq!(e.teams, "A vs B");
    let path = e.path(std::path::Path::new("data"));
    assert!(path.ends_with(std::path::Path::new("lol").join("events_9000001_grid.jsonl.zst")));
}

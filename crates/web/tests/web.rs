//! The web version answers the interface's requests as the desktop app does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use champions::Champions;
use core_model::{GameRecord, Side};
use draft_engine::DraftModel;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use views::match_data::MatchData;
use views::models::Models;
use views::replay::replay;
use views::testing::{course, drafted_game, game};
use web::{Page, SiteData};

fn games() -> Vec<GameRecord> {
    let mut games = vec![
        game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue),
        game(2, "LCS", "2026-01-11", "LYON", "C9", Side::Blue),
    ];
    for g in &mut games {
        for team in &mut g.teams {
            if team.0 .0 == "C9" {
                team.1 = "Cloud9".into();
            }
        }
    }
    games
}

fn site() -> Vec<u8> {
    site_without(BTreeMap::new())
}

/// The site's data file, when the champion list lacked `unknown_champions`.
fn site_without(unknown_champions: BTreeMap<String, u32>) -> Vec<u8> {
    let champions = Champions::load_bundled().unwrap();
    let model = DraftModel::train(&games(), &champions);
    SiteData {
        model: model.to_bytes().unwrap(),
        metrics: Vec::new(),
        matches: MatchData {
            games: games(),
            unknown_champions,
        },
    }
    .to_bytes()
    .unwrap()
}

/// Send a request the way the page does: the reply's `ok`, or its error.
fn ask(page: &mut Page, command: &str, args: Value) -> Result<Value, String> {
    let request = json!({ "command": command, "args": args }).to_string();
    let mut reply: Value = serde_json::from_slice(&page.respond(request.as_bytes())).unwrap();
    match reply.get("error") {
        Some(e) => Err(e.as_str().unwrap().into()),
        None => Ok(reply["ok"].take()),
    }
}

fn opened() -> Page {
    let mut page = Page::default();
    assert_eq!(page.open(&site()), br#"{"ok":null}"#);
    page
}

#[test]
fn it_opens_on_a_series_against_the_team_cloud9_played_last() {
    let mut page = opened();
    let view = ask(&mut page, "draft_suggest", json!({ "role": null })).unwrap();
    assert_eq!(view["opponent"]["team"]["name"], "Team LYON");
    assert_eq!(
        (&view["series"]["game"], &view["series"]["best_of"]),
        (&json!(1), &json!(3))
    );
    assert_eq!(view["stub"], false, "the model is loaded");
    let index = ask(&mut page, "scout_index", json!({})).unwrap();
    assert_eq!(index["status"]["games"], 2);
    assert_eq!(index["open_on"], "LYON");
}

#[test]
fn champions_missing_from_the_list_are_named() {
    let told = |site: Vec<u8>| {
        let mut page = Page::default();
        page.open(&site);
        let index = ask(&mut page, "scout_index", json!({})).unwrap();
        index["status"]["message"].as_str().map(str::to_string)
    };
    assert_eq!(told(site()), None);
    let message = told(site_without([("Newchamp".into(), 2)].into())).unwrap();
    assert!(message.contains("Newchamp (2 games)"), "{message}");
}

#[test]
fn a_draft_is_played_with_the_names_the_interface_sends() {
    let mut page = opened();
    let args = json!({ "ourSide": "Red", "weDraftFirst": true });
    let view = ask(&mut page, "draft_arrange", args).unwrap();
    assert_eq!(
        (&view["our_side"], &view["we_draft_first"]),
        (&json!("Red"), &json!(true))
    );
    let view = ask(&mut page, "draft_apply", json!({ "champion": "Ahri" })).unwrap();
    assert_eq!(view["red"]["bans"][0]["champion"], "Ahri");
    let twice = ask(&mut page, "draft_apply", json!({ "champion": "Ahri" }));
    assert!(twice.unwrap_err().contains("Ahri"));
    ask(&mut page, "draft_skip_ban", json!({})).unwrap();
    let view = ask(&mut page, "draft_undo", json!({})).unwrap();
    assert_eq!(view["turn"]["seq"], 1);
    ask(&mut page, "draft_reset", json!({})).unwrap();
    ask(
        &mut page,
        "draft_series_start",
        json!({ "bestOf": 5, "scrim": false }),
    )
    .unwrap();
    let unfinished = ask(&mut page, "draft_series_next", json!({ "weWon": null }));
    assert!(unfinished.is_err());
    let view = ask(&mut page, "draft_series_end", json!({})).unwrap();
    assert_eq!(view["series"], Value::Null);
    let scrim = json!({ "bestOf": 3, "scrim": true });
    let view = ask(&mut page, "draft_series_start", scrim).unwrap();
    assert_eq!(view["series"]["scrim"], true);
    ask(&mut page, "draft_series_end", json!({})).unwrap();
    let team = json!({ "team": { "id": "TL", "name": "TL" } });
    let view = ask(&mut page, "draft_set_opponent", team).unwrap();
    assert_eq!(view["opponent"]["team"]["name"], "TL");
    assert_eq!(view["us"]["team"]["id"], "C9", "the home team");
    ask(
        &mut page,
        "draft_series_start",
        json!({ "bestOf": 3, "scrim": false }),
    )
    .unwrap();
    let view = ask(&mut page, "draft_suggest", json!({ "role": null })).unwrap();
    assert!(view["series"]["chance"]["percent"].is_u64());
    ask(&mut page, "draft_series_end", json!({})).unwrap();
    let team = json!({ "team": { "id": "LYON", "name": "LYON" } });
    let view = ask(&mut page, "draft_set_us", team).unwrap();
    assert_eq!(view["us"]["team"]["name"], "LYON");
    let us = json!({ "team": { "id": "TL", "name": "TL" } });
    assert!(ask(&mut page, "draft_set_us", us).is_err(), "the opponent");
    let filter = json!({ "team": "C9", "filter": { "event": null, "from": null, "to": null } });
    let scout = ask(&mut page, "scout_team", filter).unwrap();
    assert_eq!(scout["games"], 2);
}

#[test]
fn an_edited_draft_is_handed_back_to_keep_and_can_be_restored() {
    let mut page = opened();
    let send = |page: &mut Page, request: Value| -> Value {
        serde_json::from_slice(&page.respond(request.to_string().as_bytes())).unwrap()
    };
    let looked = send(
        &mut page,
        json!({ "command": "draft_suggest", "args": { "role": null } }),
    );
    assert_eq!(looked.get("saved"), None, "nothing changed");
    let edited = send(
        &mut page,
        json!({ "command": "draft_apply", "args": { "champion": "Ahri" } }),
    );
    let saved = edited["saved"].as_str().unwrap();

    let mut again = opened();
    ask(&mut again, "restore", json!({ "saved": saved })).unwrap();
    let view = ask(&mut again, "draft_suggest", json!({ "role": null })).unwrap();
    assert_eq!(view["blue"]["bans"][0]["champion"], "Ahri");
    // Something else kept under the same name changes nothing.
    assert!(ask(&mut again, "restore", json!({ "saved": "{broken" })).is_err());
    let view = ask(&mut again, "draft_suggest", json!({ "role": null })).unwrap();
    assert_eq!(view["blue"]["bans"][0]["champion"], "Ahri");
}

#[test]
fn replay_shows_the_same_as_the_desktop() {
    let picks = [
        ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"],
        ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"],
    ];
    let winner = Some(Side::Red);
    let teams = ["C9", "TL"];
    let mut g = drafted_game(("s", 1), "2026-01-10", teams, picks, Side::Blue, winner);
    g.course = course(1800, |t| t as i32);
    let champions = Champions::load_bundled().unwrap();
    let model = DraftModel::train(std::slice::from_ref(&g), &champions);
    let site = SiteData {
        model: model.to_bytes().unwrap(),
        metrics: Vec::new(),
        matches: MatchData {
            games: vec![g.clone()],
            unknown_champions: BTreeMap::new(),
        },
    };
    let mut page = Page::default();
    page.open(&site.to_bytes().unwrap());
    let args = json!({ "series": "s", "team": "C9" });
    let web = ask(&mut page, "replay_series", args).unwrap();
    let models = Models::trained(model);
    let desktop = replay(&[g], &models, &champions, "s", "C9").unwrap();
    assert_eq!(web, serde_json::to_value(desktop).unwrap());
    assert_eq!(web["games"][0]["story"]["loser"]["side"], "Blue");
}

#[test]
fn bad_input_is_an_error_and_never_a_crash() {
    let mut page = Page::default();
    let early = ask(&mut page, "app_info", json!({}));
    assert!(early.is_err(), "nothing is open yet");
    for bad in [&b""[..], b"<!doctype html>", &site()[..200]] {
        let reply: Value = serde_json::from_slice(&page.open(bad)).unwrap();
        assert!(reply["error"].is_string(), "{reply}");
    }
    page.open(&site());
    assert!(ask(&mut page, "no_such_command", json!({})).is_err());
    assert!(ask(&mut page, "draft_apply", json!({})).is_err());
    let reply: Value = serde_json::from_slice(&page.respond(b"{")).unwrap();
    assert!(reply["error"].is_string());
}

/// The commands only the desktop app has: its Settings screen, which the web version
/// replaces with About, and the scrims, which are files on the coach's computer.
const DESKTOP_ONLY: [&str; 9] = [
    "settings_view",
    "settings_save",
    "assets_download",
    "scrims_form",
    "scrims_save",
    "scrims_index",
    "scrim_open",
    "scrim_change",
    "scrim_delete",
];

#[test]
fn it_knows_every_command_the_interface_can_send() {
    let bindings = include_str!("../../../ui/src/lib/bindings.ts");
    let sent: BTreeSet<&str> = bindings
        .lines()
        .filter_map(|l| {
            l.split_once("__TAURI_INVOKE<")?
                .1
                .split_once(">(\"")?
                .1
                .split_once('"')
        })
        .map(|(command, _)| command)
        .collect();
    assert!(sent.len() > 15, "{sent:?}");
    let mut page = opened();
    for command in sent {
        // Without its arguments a known command may fail, but never as an unknown one.
        let unknown =
            ask(&mut page, command, json!({})).is_err_and(|e| e.contains("unknown variant"));
        assert_eq!(unknown, DESKTOP_ONLY.contains(&command), "{command}");
    }
}

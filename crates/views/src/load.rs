//! Every pro game out of the match data. Reading the feeds needs files and threads, so
//! this is the one part of the crate a browser can't run (feature `grid`).

use crate::match_data::MatchData;
use grid_adapter::{parallel, GridSource};
use std::path::Path;

/// Read every series (skipping, and reporting, the ones that fail).
pub fn load_games(data_dir: &Path) -> Result<(MatchData, Vec<String>), String> {
    let source = GridSource::new(data_dir).map_err(|e| e.to_string())?;
    let mut data = MatchData::default();
    let mut errors = Vec::new();
    let read = source.each_series(parallel::background_threads(), &|_, _| {});
    for (entry, series) in source.index().entries.iter().zip(read) {
        match series {
            Ok(series) => {
                for (name, games) in &series.unresolved_champions {
                    *data.unknown_champions.entry(name.clone()).or_default() += games;
                }
                data.games.extend(series.into_games());
            }
            Err(e) => errors.push(format!("{}: {e}", entry.series_id.0)),
        }
    }
    Ok((data, errors))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// An invented series of one game, in which one team banned `bans`.
    fn feed(bans: &[&str]) -> String {
        let event = |kind: [&str; 3], id: &str, more: Value| {
            let mut e = json!({
                "id": "e", "type": kind.join("-"), "action": kind[1],
                "actor": { "type": kind[0], "id": "blue" },
                "target": { "type": kind[2], "id": id, "state": { "name": id } },
            });
            if let (Some(e), Value::Object(more)) = (e.as_object_mut(), more) {
                e.extend(more);
            }
            e
        };
        let mut events = vec![event(["grid", "started", "feed"], "feed", json!({}))];
        events.extend(bans.iter().map(|champion| {
            let on = json!({ "seriesState": { "games": [{ "id": "g1" }] } });
            event(["team", "banned", "character"], champion, on)
        }));
        let team = |side: &str| json!({ "id": side, "name": side, "side": side, "players": [] });
        let game = json!({ "id": "g1", "teams": [team("blue"), team("red")] });
        let state = json!({ "valid": true, "games": [game] });
        let end = json!({ "includesFullState": true, "seriesState": state });
        events.push(event(["tournament", "ended", "series"], "s", end));
        json!({ "id": "1", "sequenceNumber": 1, "events": events }).to_string()
    }

    #[test]
    fn champions_the_list_does_not_have_are_counted_over_all_series() {
        let dir = std::env::temp_dir().join(format!("views-load-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lol")).unwrap();
        let mut index = String::from("series_id,event,stage,scheduled_start,teams,file\n");
        let series: [&[&str]; 4] = [
            &["Ahri", "Newchamp"],
            &["Ahri"],
            &["Newchamp", "Otherchamp"],
            &["Newchamp"],
        ];
        for (i, bans) in series.iter().enumerate() {
            let file = format!("lol/{i}.jsonl.zst");
            index += &format!("{i},Cup,Final,2026-01-10T00:00:00Z,A vs B,{file}\n");
            let packed = zstd::encode_all(feed(bans).as_bytes(), 1).unwrap();
            std::fs::write(dir.join(file), packed).unwrap();
        }
        std::fs::write(dir.join("lol/series.csv"), index).unwrap();

        let (data, unreadable) = load_games(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(unreadable.is_empty(), "{unreadable:?}");
        let bans: Vec<_> = data.games.iter().map(|g| g.draft.actions.len()).collect();
        assert_eq!(bans, [1, 1, 0, 0], "the known ones");
        let unknown: Vec<_> = data.unknown_champions.into_iter().collect();
        assert_eq!(unknown, [("Newchamp".into(), 3), ("Otherchamp".into(), 1)]);
    }

    #[test]
    fn a_missing_data_folder_is_an_error_not_a_panic() {
        assert!(load_games(Path::new("no-such-folder")).is_err());
    }
}

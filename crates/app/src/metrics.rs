//! Headline numbers from training (`<cache>/metrics/draft.json`) for Settings. Read
//! leniently: a missing or changed field drops its line instead of failing.

use serde_json::Value;
use std::path::Path;

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn ratio(v: &Value, hits: &str, total: &str) -> Option<f64> {
    let h = v.get(hits)?.as_f64()?;
    let t = v.get(total)?.as_f64()?;
    (t > 0.0).then(|| h / t)
}

fn hit_rate(v: &Value, key: &str) -> Option<f64> {
    ratio(v.get(key)?, "hits", "total")
}

/// How often the real ban/pick was in the top 5, against popularity.
pub fn draft_lines(m: &Value) -> Vec<String> {
    let Some(test) = m.get("test") else {
        return vec![];
    };
    let k = test.get("k").and_then(Value::as_u64).unwrap_or(5);
    let games = test.get("games").and_then(Value::as_u64).unwrap_or(0);
    let mut out = Vec::new();
    if let (Some(model), Some(base)) = (
        hit_rate(test, "pick_model"),
        hit_rate(test, "pick_baseline"),
    ) {
        let by_role = hit_rate(test, "pick_baseline_role")
            .map(|r| format!(", by role {}", pct(r)))
            .unwrap_or_default();
        out.push(format!(
            "Picks: the real pick is in the top {k} {} of the time (popularity {}{by_role}), {} test games",
            pct(model),
            pct(base),
            games
        ));
    }
    if let (Some(model), Some(base)) = (hit_rate(test, "ban_model"), hit_rate(test, "ban_baseline"))
    {
        out.push(format!(
            "Bans: in the top {k} {} of the time (popularity {})",
            pct(model),
            pct(base)
        ));
    }
    out.extend(opponent_lines(m));
    out
}

/// What knowing the opponent adds (specs/10-opponent-draft.md).
pub fn opponent_lines(m: &Value) -> Vec<String> {
    let Some(o) = m.get("opponent") else {
        return vec![];
    };
    // "41.0% in game 1 (30.0% without, 33.0% with another team's history)"
    let phase = |decision: &str, key: &str, when: &str| {
        let g = o.get(decision)?.get(key)?;
        Some(format!(
            "{} in {when} ({} without, {} with another team's history)",
            pct(hit_rate(g, "with")?),
            pct(hit_rate(g, "without")?),
            pct(hit_rate(g, "stranger")?),
        ))
    };
    let mut out: Vec<String> = [
        ("bans", "our bans"),
        ("picks", "their picks"),
        ("likely_bans", "their bans"),
    ]
    .iter()
    .filter_map(|(key, name)| {
        let phases: Vec<String> = [("game1", "game 1"), ("later", "later games")]
            .iter()
            .filter_map(|(k, when)| phase(key, k, when))
            .collect();
        (!phases.is_empty()).then(|| format!("Known opponent, {name}: {}", phases.join(", ")))
    })
    .collect();
    let used = |key: &str| {
        let weight = o.get(key)?.get("weight")?.as_f64()?;
        Some(if weight > 0.0 {
            "move the ranking"
        } else {
            "show as evidence only (no reliable gain)"
        })
    };
    if let (Some(pools), Some(bans)) = (used("pool"), used("ban_habit")) {
        out.push(format!(
            "Their champion pools {pools}; their ban habits {bans}"
        ));
    }
    out
}

/// The lines for the metrics file at `path`; none when it can't be read.
pub fn read_lines(path: &Path) -> Vec<String> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .map(|m| draft_lines(&m))
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn draft_lines_compare_the_model_with_popularity() {
        let m = json!({ "test": {
            "k": 5, "games": 100,
            "ban_model": { "hits": 30, "total": 100 },
            "ban_baseline": { "hits": 25, "total": 100 },
            "pick_model": { "hits": 60, "total": 100 },
            "pick_baseline": { "hits": 20, "total": 100 },
            "pick_baseline_role": { "hits": 40, "total": 100 }
        }});
        assert_eq!(
            draft_lines(&m),
            vec![
                "Picks: the real pick is in the top 5 60.0% of the time (popularity 20.0%, by role 40.0%), 100 test games",
                "Bans: in the top 5 30.0% of the time (popularity 25.0%)",
            ]
        );
    }

    #[test]
    fn a_known_opponent_is_compared_with_none_and_with_a_stranger() {
        let hits = |h: u32| json!({ "hits": h, "total": 100 });
        let gain = json!({ "without": hits(30), "with": hits(41), "stranger": hits(33) });
        let none = json!({ "hits": 0, "total": 0 });
        let empty = json!({ "without": none, "with": none, "stranger": none });
        let m = json!({ "test": {}, "opponent": {
            "pool": { "weight": 2.0 },
            "ban_habit": { "weight": 0.0 },
            "bans": { "game1": gain, "later": gain },
            "picks": { "game1": gain, "later": empty },
            "likely_bans": { "game1": gain, "later": empty },
        }});
        assert_eq!(
            opponent_lines(&m),
            vec![
                "Known opponent, our bans: 41.0% in game 1 (30.0% without, 33.0% with another team's history), 41.0% in later games (30.0% without, 33.0% with another team's history)",
                "Known opponent, their picks: 41.0% in game 1 (30.0% without, 33.0% with another team's history)",
                "Known opponent, their bans: 41.0% in game 1 (30.0% without, 33.0% with another team's history)",
                "Their champion pools move the ranking; their ban habits show as evidence only (no reliable gain)",
            ]
        );
        assert_eq!(
            draft_lines(&m),
            opponent_lines(&m),
            "shown with the draft model"
        );
        assert!(
            opponent_lines(&json!({ "test": {} })).is_empty(),
            "older metrics files"
        );
    }

    #[test]
    fn missing_or_changed_fields_drop_lines_without_failing() {
        assert!(draft_lines(&json!({})).is_empty());
        // A zero total is not a 0% (or NaN) line.
        let m = json!({ "test": { "pick_model": { "hits": 0, "total": 0 }, "pick_baseline": { "hits": 0, "total": 0 } } });
        assert!(draft_lines(&m).is_empty());
    }

    #[test]
    fn unreadable_files_give_no_lines() {
        let dir = crate::test_support::temp_dir("metrics-read");
        assert!(read_lines(&dir.join("nope.json")).is_empty());
        let bad = dir.join("bad.json");
        std::fs::write(&bad, "not json").unwrap();
        assert!(read_lines(&bad).is_empty());
        let good = dir.join("draft.json");
        std::fs::write(
            &good,
            r#"{"test":{"k":5,"games":1,"pick_model":{"hits":1,"total":2},"pick_baseline":{"hits":1,"total":4}}}"#,
        )
        .unwrap();
        assert_eq!(read_lines(&good).len(), 1);
    }
}

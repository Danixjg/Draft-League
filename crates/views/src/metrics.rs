//! How good the suggestions are, from the training report (`metrics/draft.json`), as
//! Settings and About show it.

use draft_engine::{Compared, DraftReport, HitRate, Scores};
use serde::Serialize;

/// How often the real choice was among the first `top` of a list, in percent.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ResultsView {
    pub top: u32,
    /// Games it was measured on.
    pub games: u32,
    pub rows: Vec<ResultRow>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ResultRow {
    pub name: String,
    pub ours: i32,
    /// The champions taken most in the latest games.
    pub popular: i32,
    /// The champions the players picked most.
    pub most_played: i32,
    /// Ours in the latest year only.
    pub this_year: i32,
    /// Ours when the match data is a month old.
    pub month_old: i32,
}

/// The results in the text of a report; `None` when this build can't read it, or nothing
/// was measured.
pub fn results(json: &[u8]) -> Option<ResultsView> {
    let report: DraftReport = serde_json::from_slice(json).ok()?;
    let r = &report.results;
    let percent = |h: HitRate| (h.rate() * 100.0).round() as i32;
    let row = |name: &str, of: fn(&Scores) -> Compared| {
        let all = of(&r.all);
        ResultRow {
            name: name.into(),
            ours: percent(all.model),
            popular: percent(all.popular),
            most_played: percent(all.most_played),
            this_year: percent(of(&r.this_year).model),
            month_old: percent(of(&r.month_old).model),
        }
    };
    (r.all.games > 0).then(|| ResultsView {
        top: u32::try_from(report.k).unwrap_or(u32::MAX),
        games: r.all.games,
        rows: vec![
            row("Picks, role chosen", |s| s.picks_in_role),
            row("Picks, any role", |s| s.picks),
            row("Bans", |s| s.bans),
        ],
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use draft_engine::{Results, Weights};

    fn report(games: u32) -> Vec<u8> {
        let hits = |hits| HitRate { hits, total: 100 };
        let compared = |ours: u32| Compared {
            model: hits(ours),
            unknown_team: hits(50),
            popular: hits(40),
            most_played: hits(30),
        };
        let scores = |less: u32| Scores {
            games,
            bans: compared(55 - less),
            picks_in_role: compared(80 - less),
            picks: compared(60 - less),
        };
        let report = DraftReport {
            format: 6,
            k: 5,
            weights: Weights::default(),
            games: 1000,
            results: Results {
                all: scores(0),
                this_year: scores(5),
                month_old: scores(20),
                ..Results::default()
            },
        };
        serde_json::to_vec(&report).unwrap()
    }

    #[test]
    fn compares_us_with_the_simple_lists() {
        let v = results(&report(340)).unwrap();
        assert_eq!((v.top, v.games), (5, 340));
        let rows: Vec<_> = v
            .rows
            .iter()
            .map(|r| (r.name.as_str(), r.ours, r.this_year, r.month_old))
            .collect();
        assert_eq!(
            rows,
            [
                ("Picks, role chosen", 80, 75, 60),
                ("Picks, any role", 60, 55, 40),
                ("Bans", 55, 50, 35),
            ]
        );
        assert_eq!((v.rows[0].popular, v.rows[0].most_played), (40, 30));
    }

    #[test]
    fn nothing_measured_or_readable_gives_no_results() {
        assert_eq!(results(&report(0)), None);
        assert_eq!(results(b""), None);
        assert_eq!(results(b"{\"test\":{}}"), None, "an older report");
    }
}

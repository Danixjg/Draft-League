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
    /// Each player's champion among those named before its draft, one game earlier, two,
    /// and three or more.
    pub next_games: Vec<i32>,
    pub series: Option<SeriesResult>,
}

/// How good the chances to win a best of 3 or 5 are, in percent.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct SeriesResult {
    /// Series it was measured on.
    pub series: u32,
    /// How often the favourite won, and how often it was expected to.
    pub favourite: i32,
    pub expected: i32,
    /// How often the team with the better record won.
    pub better_record: i32,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ResultRow {
    pub name: String,
    pub ours: i32,
    /// The champions taken most in the latest games.
    pub popular: i32,
    /// The champions the players picked most.
    pub most_played: i32,
    /// Ours in the latest year only, when that was measured.
    pub this_year: Option<i32>,
    /// Ours when the match data is a month old, when that was measured.
    pub month_old: Option<i32>,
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
            this_year: Some(percent(of(&r.this_year).model)),
            month_old: Some(percent(of(&r.month_old).model)),
        }
    };
    let later = |(name, c): (&str, &Compared)| ResultRow {
        name: name.into(),
        ours: percent(c.model),
        popular: percent(c.popular),
        most_played: percent(c.most_played),
        this_year: None,
        month_old: None,
    };
    let when = [
        "A player's pick, before the draft",
        "One game earlier",
        "Two games earlier",
        "Three or more games earlier",
    ];
    (r.all.games > 0).then(|| ResultsView {
        top: u32::try_from(report.k).unwrap_or(u32::MAX),
        games: r.all.games,
        rows: [
            row("Picks, role chosen", |s| s.picks_in_role),
            row("Picks, any role", |s| s.picks),
            row("Bans", |s| s.bans),
        ]
        .into_iter()
        .chain(when.into_iter().zip(&r.next_games).map(later))
        .collect(),
        next_games: r.next_games.iter().map(|c| percent(c.model)).collect(),
        series: (r.series.favourite.total > 0).then(|| SeriesResult {
            series: r.series.favourite.total,
            favourite: percent(r.series.favourite),
            expected: (r.series.expected * 100.0).round() as i32,
            better_record: percent(r.series.better_record),
        }),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use draft_engine::{Results, SeriesScores, Weights};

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
                next_games: [65, 52, 38, 32].map(compared),
                series: SeriesScores {
                    favourite: HitRate {
                        hits: 80,
                        total: 111,
                    },
                    better_record: HitRate {
                        hits: 81,
                        total: 111,
                    },
                    expected: 0.688,
                },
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
                ("Picks, role chosen", 80, Some(75), Some(60)),
                ("Picks, any role", 60, Some(55), Some(40)),
                ("Bans", 55, Some(50), Some(35)),
                ("A player's pick, before the draft", 65, None, None),
                ("One game earlier", 52, None, None),
                ("Two games earlier", 38, None, None),
                ("Three or more games earlier", 32, None, None),
            ]
        );
        assert_eq!((v.rows[0].popular, v.rows[0].most_played), (40, 30));
        assert_eq!(v.next_games, [65, 52, 38, 32]);
        let s = v.series.unwrap();
        assert_eq!(
            (s.favourite, s.expected, s.better_record, s.series),
            (72, 69, 73, 111)
        );
    }

    #[test]
    fn nothing_measured_or_readable_gives_no_results() {
        assert_eq!(results(&report(0)), None);
        assert_eq!(results(b""), None);
        assert_eq!(results(b"{\"test\":{}}"), None, "an older report");
    }
}

//! How good the suggestions are, from the training report (`metrics/draft.json`), in the
//! words Settings and About show.

use draft_engine::{Compared, DraftReport, HitRate, Scores};

fn pct(h: HitRate) -> String {
    format!("{:.0}%", h.rate() * 100.0)
}

/// The lines for the text of a report; none when this build can't read it.
pub fn lines(json: &[u8]) -> Vec<String> {
    serde_json::from_slice(json)
        .map(|report| report_lines(&report))
        .unwrap_or_default()
}

fn report_lines(report: &DraftReport) -> Vec<String> {
    let r = &report.results;
    if r.all.games == 0 {
        return Vec::new();
    }
    let against = |c: Compared| {
        format!(
            "{} of the time ({} for the most popular lately, {} for the players' most-played)",
            pct(c.model),
            pct(c.popular),
            pct(c.most_played),
        )
    };
    let three = |s: &Scores| {
        let [role, any, bans] = [s.picks_in_role, s.picks, s.bans].map(|c| pct(c.model));
        format!("{role}, {any} and {bans}")
    };
    let mut out = vec![
        format!(
            "Picks in a chosen role: the real one is in the top {} {}",
            report.k,
            against(r.all.picks_in_role)
        ),
        format!("Picks in any role: {}", against(r.all.picks)),
        format!("Bans: {}", against(r.all.bans)),
    ];
    if r.this_year.games > 0 {
        out.push(format!("This year alone: {}", three(&r.this_year)));
    }
    out.push(format!(
        "With match data a month old: {}, so keep it up to date",
        three(&r.month_old)
    ));
    out.push(format!(
        "Measured on {} games of series it didn't learn from, each knowing only the games before it",
        r.all.games
    ));
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use draft_engine::{Results, Weights};

    fn report(games: u32) -> DraftReport {
        let hits = |hits| HitRate { hits, total: 100 };
        let compared = |ours| Compared {
            model: hits(ours),
            unknown_team: hits(50),
            popular: hits(40),
            most_played: hits(30),
        };
        let scores = |games| Scores {
            games,
            bans: compared(55),
            picks_in_role: compared(80),
            picks: compared(60),
        };
        DraftReport {
            format: 5,
            k: 5,
            weights: Weights::default(),
            games: 1000,
            results: Results {
                all: scores(games),
                this_year: scores(games),
                month_old: scores(games),
                ..Results::default()
            },
        }
    }

    #[test]
    fn says_how_often_it_is_right_next_to_the_simple_lists() {
        let json = serde_json::to_vec(&report(340)).unwrap();
        assert_eq!(
            lines(&json),
            [
                "Picks in a chosen role: the real one is in the top 5 80% of the time (40% for the most popular lately, 30% for the players' most-played)",
                "Picks in any role: 60% of the time (40% for the most popular lately, 30% for the players' most-played)",
                "Bans: 55% of the time (40% for the most popular lately, 30% for the players' most-played)",
                "This year alone: 80%, 60% and 55%",
                "With match data a month old: 80%, 60% and 55%, so keep it up to date",
                "Measured on 340 games of series it didn't learn from, each knowing only the games before it",
            ]
        );
    }

    #[test]
    fn nothing_measured_or_readable_gives_no_lines() {
        assert!(report_lines(&report(0)).is_empty());
        assert!(lines(b"").is_empty());
        assert!(lines(b"{\"test\":{}}").is_empty(), "an older report");
    }
}

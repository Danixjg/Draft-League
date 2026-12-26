//! A suggestion with its reasons as figures. Each figure carries the sentence it stands
//! for, which the interface shows on hover and gives to screen readers.

use crate::draft_view::name_of;
use crate::opponent_view::record;
use champions::Champions;
use core_model::Role;
use draft_engine::{Evidence, EvidenceKind, Suggestion};
use serde::Serialize;

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SuggestionView {
    pub champion: String,
    pub name: String,
    pub likely: LikelyView,
    /// The role it is suggested for, then others it is played in.
    pub roles: Vec<RoleView>,
    pub recent: Option<RecentView>,
    pub wins: Option<WinsView>,
    pub matchups: Vec<MatchupView>,
    /// Players of the known opponent who pick it, the most first.
    pub players: Vec<PlayerPicksView>,
    pub their_bans: Option<RecentView>,
    /// Bans of other teams against the known opponent.
    pub bans_against: Option<RecentView>,
    /// The banning team banned it earlier in the series.
    pub banned_before: Option<BannedBeforeView>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct BannedBeforeView {
    /// The last game they did.
    pub game: u8,
    pub text: String,
}

/// How likely it is, compared with the first suggestion.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct LikelyView {
    /// 100 for the first.
    pub percent: i32,
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct RoleView {
    pub role: Role,
    pub percent: i32,
    pub text: String,
}

/// In how many of the latest games.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct RecentView {
    pub games: u32,
    pub of: u32,
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct WinsView {
    pub won: u32,
    pub percent: i32,
    pub games: u32,
    pub text: String,
}

/// Picked into the lane opponent's champion, or next to the lane partner's, more than usual.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct MatchupView {
    pub champion: String,
    /// Next to it; else into it.
    pub partner: bool,
    /// "1.4": how many times the usual rate.
    pub times: String,
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct PlayerPicksView {
    pub name: String,
    pub picks: u32,
    pub wins: u32,
    pub text: String,
}

fn percent(share: f32) -> i32 {
    (share * 100.0).round() as i32
}

/// Odds above this turned out too sure when any role was open: said 47%, it happened 27%.
/// So above it the sentence promises less.
const SURE: f32 = 0.4;

/// `first`: the odds of the first suggestion.
pub(crate) fn suggestion_view(s: &Suggestion, first: f32, champions: &Champions) -> SuggestionView {
    let likely = if s.score > SURE {
        "Likely to be next: more than 25%".into()
    } else {
        format!("Likely to be next: about {}%", percent(s.score).max(1))
    };
    let mut out = SuggestionView {
        champion: s.champion.0.clone(),
        name: name_of(champions, &s.champion),
        likely: LikelyView {
            percent: percent(s.score / first),
            text: likely,
        },
        roles: Vec::new(),
        recent: None,
        wins: None,
        matchups: Vec::new(),
        players: Vec::new(),
        their_bans: None,
        bans_against: None,
        banned_before: None,
    };
    for e in &s.evidence {
        out.add(e, champions);
    }
    out
}

impl SuggestionView {
    fn add(&mut self, e: &Evidence, champions: &Champions) {
        let of = e.sample;
        let count = e.value.round() as u32;
        if of == 0 {
            return;
        }
        match &e.kind {
            EvidenceKind::Presence => {
                self.recent = Some(RecentView {
                    games: count,
                    of,
                    text: format!("Picked or banned in {count} of the latest {of} games"),
                });
            }
            EvidenceKind::BannedByTeam => {
                self.their_bans = Some(RecentView {
                    games: count,
                    of,
                    text: format!("They banned it in {count} of their latest {of} games"),
                });
            }
            EvidenceKind::BannedAgainst => {
                self.bans_against = Some(RecentView {
                    games: count,
                    of,
                    text: format!("Banned against them in {count} of their latest {of} games"),
                });
            }
            EvidenceKind::BannedThisSeries { game } => {
                let text = if of == 1 {
                    "This team banned it in game 1".into()
                } else {
                    format!("This team banned it in {count} of the {of} games so far")
                };
                self.banned_before = Some(BannedBeforeView { game: *game, text });
            }
            EvidenceKind::Wins => {
                self.wins = Some(WinsView {
                    won: count,
                    percent: percent(e.value / of as f32),
                    games: of,
                    text: format!("Won {count} of {of} games"),
                });
            }
            EvidenceKind::RoleShare(role) => {
                let percent = percent(e.value);
                self.roles.push(RoleView {
                    role: *role,
                    percent,
                    text: format!("Played {role:?} in {percent}% of its {of} games"),
                });
            }
            EvidenceKind::Into { champion, games } => {
                self.add_matchup(champion, false, *games, e, champions);
            }
            EvidenceKind::With { champion, games } => {
                self.add_matchup(champion, true, *games, e, champions);
            }
            EvidenceKind::PickedBy {
                player,
                wins,
                known_results,
            } => {
                let record = record(count, of, *wins, *known_results);
                self.players.push(PlayerPicksView {
                    name: player.clone(),
                    picks: count,
                    wins: *wins,
                    text: format!("{player} picked it in {record}"),
                });
            }
        }
    }

    fn add_matchup(
        &mut self,
        other: &core_model::ChampionId,
        partner: bool,
        games: u32,
        e: &Evidence,
        champions: &Champions,
    ) {
        let times = format!("{:.1}", e.value);
        let how = if partner { "with" } else { "into" };
        self.matchups.push(MatchupView {
            champion: other.0.clone(),
            partner,
            text: format!(
                "Picked {how} {} in {games} of {} games, {times} times the usual rate",
                name_of(champions, other),
                e.sample
            ),
            times,
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use core_model::ChampionId;

    fn view(score: f32, first: f32, evidence: Vec<Evidence>) -> SuggestionView {
        let s = Suggestion {
            champion: ChampionId("KSante".into()),
            score,
            evidence,
        };
        suggestion_view(&s, first, &Champions::load_bundled().unwrap())
    }

    fn e(kind: EvidenceKind, value: f32, sample: u32) -> Evidence {
        Evidence::new(kind, value, sample)
    }

    #[test]
    fn every_reason_is_a_figure_with_its_sentence() {
        let into = EvidenceKind::Into {
            champion: ChampionId("Rumble".into()),
            games: 56,
        };
        let with = EvidenceKind::With {
            champion: ChampionId("Jinx".into()),
            games: 12,
        };
        let v = view(
            0.12,
            0.12,
            vec![
                e(into, 1.42, 295),
                e(with, 3.0, 30),
                e(EvidenceKind::Presence, 49.0, 100),
                e(EvidenceKind::Wins, 244.0, 459),
                e(EvidenceKind::RoleShare(Role::Top), 0.97, 459),
                e(EvidenceKind::BannedByTeam, 14.0, 40),
            ],
        );
        assert_eq!(v.name, "K'Sante");
        let recent = v.recent.unwrap();
        assert_eq!((recent.games, recent.of), (49, 100));
        assert_eq!(
            recent.text,
            "Picked or banned in 49 of the latest 100 games"
        );
        let wins = v.wins.unwrap();
        assert_eq!((wins.won, wins.percent, wins.games), (244, 53, 459));
        assert_eq!(wins.text, "Won 244 of 459 games");
        assert_eq!((v.roles[0].role, v.roles[0].percent), (Role::Top, 97));
        assert_eq!(v.roles[0].text, "Played Top in 97% of its 459 games");
        let [into, with] = v.matchups.as_slice() else {
            panic!("{:?}", v.matchups);
        };
        assert_eq!(
            (into.champion.as_str(), into.partner, into.times.as_str()),
            ("Rumble", false, "1.4")
        );
        assert_eq!(
            into.text,
            "Picked into Rumble in 56 of 295 games, 1.4 times the usual rate"
        );
        assert!(with.partner && with.text.starts_with("Picked with Jinx in 12 of 30 games"));
        let bans = v.their_bans.unwrap();
        assert_eq!(bans.text, "They banned it in 14 of their latest 40 games");
        assert!(v.bans_against.is_none() && v.banned_before.is_none());
    }

    #[test]
    fn a_ban_says_who_else_does_it_and_whether_this_team_did_before() {
        let before =
            |game, times, played| e(EvidenceKind::BannedThisSeries { game }, times, played);
        let v = view(
            0.1,
            0.1,
            vec![e(EvidenceKind::BannedAgainst, 13.0, 40), before(1, 1.0, 1)],
        );
        let against = v.bans_against.unwrap();
        assert_eq!((against.games, against.of), (13, 40));
        assert_eq!(
            against.text,
            "Banned against them in 13 of their latest 40 games"
        );
        let first = v.banned_before.unwrap();
        assert_eq!(
            (first.game, first.text.as_str()),
            (1, "This team banned it in game 1")
        );
        let later = view(0.1, 0.1, vec![before(2, 1.0, 3)])
            .banned_before
            .unwrap();
        assert_eq!(
            (later.game, later.text.as_str()),
            (2, "This team banned it in 1 of the 3 games so far")
        );
    }

    #[test]
    fn a_players_picks_say_what_is_known_of_the_results() {
        let picked = |wins, known_results, picks| {
            let kind = EvidenceKind::PickedBy {
                player: "Ada".into(),
                wins,
                known_results,
            };
            view(0.1, 0.1, vec![e(kind, picks, 40)]).players.remove(0)
        };
        let p = picked(8, 12, 12.0);
        assert_eq!((p.name.as_str(), p.picks, p.wins), ("Ada", 12, 8));
        assert_eq!(p.text, "Ada picked it in 12 of 40 games, won 8");
        assert_eq!(
            picked(8, 11, 12.0).text,
            "Ada picked it in 12 of 40 games, won 8 of the 11 with a known result"
        );
        assert_eq!(picked(0, 0, 2.0).text, "Ada picked it in 2 of 40 games");
    }

    #[test]
    fn likely_is_measured_against_the_first_and_never_promises_too_much() {
        let v = view(0.06, 0.12, vec![]);
        assert_eq!(v.likely.percent, 50);
        assert_eq!(v.likely.text, "Likely to be next: about 6%");
        let sure = view(0.55, 0.55, vec![]);
        assert_eq!(sure.likely.percent, 100);
        assert_eq!(sure.likely.text, "Likely to be next: more than 25%");
    }

    #[test]
    fn without_games_there_are_no_figures() {
        let v = view(
            0.01,
            0.01,
            vec![
                e(EvidenceKind::Presence, 0.0, 0),
                e(EvidenceKind::Wins, 0.0, 0),
            ],
        );
        assert!(v.recent.is_none() && v.wins.is_none());
    }
}

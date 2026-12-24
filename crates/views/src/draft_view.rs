//! Draft screen view model: a `DraftState` plus the draft model → two columns of
//! ban/pick slots, the current turn, and the top-5 suggestions with evidence lines.

use crate::opponent_view::OpponentView;
use champions::Champions;
use core_model::{ActionKind, ChampionId, DraftAction, Role, Side};
use draft_engine::{
    is_skipped_ban, DraftModel, DraftState, Evidence, EvidenceKind, Opponent, Turn,
};
use serde::Serialize;

/// Suggestions shown per turn.
pub const SUGGESTIONS: usize = 5;

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SlotView {
    /// Champion id once picked/banned; `None` for a skipped ban.
    pub champion: Option<String>,
    /// The champion's name, or "No ban" for a skipped ban.
    pub name: Option<String>,
    /// This slot is the one being filled now.
    pub active: bool,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SideView {
    pub side: Side,
    pub ours: bool,
    /// This side drafts first.
    pub first: bool,
    pub bans: Vec<SlotView>,
    pub picks: Vec<SlotView>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct TurnView {
    pub seq: u8,
    pub side: Side,
    pub kind: ActionKind,
    pub ours: bool,
    /// "Blue ban 3 of 5".
    pub text: String,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SuggestionView {
    pub champion: String,
    pub name: String,
    pub score: f32,
    /// One readable line per evidence item ("Picked or banned in 68% of games, n = 412").
    pub evidence: Vec<String>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct DraftView {
    pub our_side: Side,
    pub we_draft_first: bool,
    pub blue: SideView,
    pub red: SideView,
    pub turn: Option<TurnView>,
    /// Who the suggestions are for (the side whose turn it is).
    pub suggestions_for: Option<Side>,
    pub suggestions: Vec<SuggestionView>,
    /// The one role the pick suggestions are for; `None`: any that is still open.
    pub suggestion_role: Option<Role>,
    /// Roles the side to move still has to pick for; empty on a ban.
    pub open_roles: Vec<Role>,
    pub can_undo: bool,
    pub complete: bool,
    /// No trained draft model is loaded: suggestions carry no statistics.
    pub stub: bool,
    /// The series this draft belongs to.
    pub series: Option<SeriesView>,
    /// The team this draft prepares for.
    pub opponent: Option<OpponentView>,
}

/// A best-of series, with its Fearless locks.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SeriesView {
    /// 1-based number of the game on screen: the one being drafted, or the
    /// last game played once the series is over.
    pub game: u8,
    pub best_of: u8,
    pub wins: u8,
    pub losses: u8,
    /// Champions nobody can pick this game, in game and draft order.
    pub locked: Vec<LockedView>,
    /// The draft is complete and the series isn't decided: "Next game" works.
    pub can_next: bool,
    /// A team has won the majority, or every game was played.
    pub over: bool,
    /// Before the first ban of a later game: whether we choose a side or the draft order
    /// (we lost the last game) or they do. `None` otherwise.
    pub we_choose: Option<bool>,
}

/// A champion locked by Fearless.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct LockedView {
    pub champion: String,
    pub name: String,
    /// The game it was played in (1-based).
    pub game: u8,
    /// Played by our team (else by the opponent).
    pub ours: bool,
}

/// What a skipped ban slot shows.
pub const NO_BAN_NAME: &str = "No ban";

pub(crate) fn name_of(champions: &Champions, id: &ChampionId) -> String {
    champions
        .by_id(id)
        .map_or_else(|| id.0.clone(), |c| c.name.clone())
}

fn pct(v: f32) -> i32 {
    // Rounded percentage of a share in 0..=1.
    (v * 100.0).round() as i32
}

/// One readable line for an evidence item, with its sample size.
pub fn evidence_line(e: &Evidence, champions: &Champions) -> String {
    let count = e.value.round() as u32;
    match &e.kind {
        EvidenceKind::Presence => format!(
            "Picked or banned in {count} of the latest {} games",
            e.sample
        ),
        EvidenceKind::WinRate => format!("Won {}% of games, n = {}", pct(e.value), e.sample),
        EvidenceKind::RoleShare => {
            format!(
                "Played in this role {}% of the time, n = {}",
                pct(e.value),
                e.sample
            )
        }
        EvidenceKind::Into { champion, games } => format!(
            "Picked into {} in {games} of {} games, {:.1} times the usual rate",
            name_of(champions, champion),
            e.sample,
            e.value
        ),
        EvidenceKind::With { champion, games } => format!(
            "Picked with {} in {games} of {} games, {:.1} times the usual rate",
            name_of(champions, champion),
            e.sample,
            e.value
        ),
        EvidenceKind::Flex => format!("Flex pick: played in {count} roles, n = {}", e.sample),
        EvidenceKind::PickedBy {
            player,
            wins,
            known_results,
        } => {
            let won = match *known_results {
                0 => String::new(),
                n if n == count => format!(", won {wins}"),
                n => format!(", won {wins} of the {n} with a known result"),
            };
            format!("{player} picked it in {count} of {} games{won}", e.sample)
        }
        EvidenceKind::BannedByTeam => {
            format!("They banned it in {count} of {} games", e.sample)
        }
    }
}

fn side_view(s: &DraftState, next: Option<Turn>, side: Side, champions: &Champions) -> SideView {
    let ours = side == s.our_side;
    let of = |kind: ActionKind| -> Vec<&DraftAction> {
        s.actions
            .iter()
            .filter(|a| a.side == side && a.kind == kind)
            .collect()
    };
    let slots = |kind: ActionKind| -> Vec<SlotView> {
        let done = of(kind);
        let active_here = next.is_some_and(|t| t.side == side && t.kind == kind);
        (0..5)
            .map(|i| {
                let action = done.get(i).filter(|a| !is_skipped_ban(a));
                let skipped = done.get(i).is_some_and(|a| is_skipped_ban(a));
                SlotView {
                    champion: action.map(|a| a.champion.0.clone()),
                    name: if skipped {
                        Some(NO_BAN_NAME.into())
                    } else {
                        action.map(|a| name_of(champions, &a.champion))
                    },
                    active: active_here && i == done.len(),
                }
            })
            .collect()
    };
    SideView {
        side,
        ours,
        first: side == s.first,
        bans: slots(ActionKind::Ban),
        picks: slots(ActionKind::Pick),
    }
}

fn turn_view(s: &DraftState, t: Turn) -> TurnView {
    let what = match t.kind {
        ActionKind::Ban => "ban",
        ActionKind::Pick => "pick",
    };
    let n = s.count(t.side, t.kind) + 1;
    TurnView {
        seq: t.seq,
        side: t.side,
        kind: t.kind,
        ours: t.side == s.our_side,
        text: format!("{:?} {what} {n} of 5", t.side),
    }
}

/// What the suggestions are based on.
#[derive(Clone, Copy)]
pub struct Advice<'a> {
    pub model: &'a DraftModel,
    /// No trained model is loaded.
    pub stub: bool,
    /// The team we're drafting against, when it's known.
    pub opponent: Option<Opponent<'a>>,
}

/// The Draft screen. `role` narrows pick suggestions to one role.
pub fn draft_view(
    s: &DraftState,
    advice: Advice<'_>,
    champions: &Champions,
    role: Option<Role>,
) -> DraftView {
    let Advice {
        model,
        stub,
        opponent,
    } = advice;
    let turn = s.next_turn();
    let mut open_roles = Vec::new();
    let mut suggestion_role = None;
    let mut list = Vec::new();
    if let Some(t) = turn {
        // Suggestions are for whoever moves: score the draft from their side.
        let theirs = DraftState {
            our_side: t.side,
            ..s.clone()
        };
        list = match t.kind {
            ActionKind::Ban => model.suggest_bans_against(&theirs, opponent, SUGGESTIONS),
            ActionKind::Pick => {
                open_roles = model.open_roles(s, t.side);
                suggestion_role = role.filter(|r| open_roles.contains(r));
                model.suggest_picks_against(&theirs, opponent, suggestion_role, SUGGESTIONS)
            }
        };
    }
    let suggestions = list
        .iter()
        .map(|sg| SuggestionView {
            champion: sg.champion.0.clone(),
            name: name_of(champions, &sg.champion),
            score: sg.score,
            evidence: sg
                .evidence
                .iter()
                .map(|e| evidence_line(e, champions))
                .collect(),
        })
        .collect();
    DraftView {
        our_side: s.our_side,
        we_draft_first: s.we_draft_first(),
        blue: side_view(s, turn, Side::Blue, champions),
        red: side_view(s, turn, Side::Red, champions),
        turn: turn.map(|t| turn_view(s, t)),
        suggestions_for: turn.map(|t| t.side),
        suggestions,
        suggestion_role,
        open_roles,
        can_undo: !s.actions.is_empty(),
        complete: turn.is_none(),
        stub,
        series: None,
        opponent: None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use core_model::{ActionKind as K, Side as S};

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    fn id(s: &str) -> ChampionId {
        ChampionId(s.into())
    }

    fn view_with(model: &DraftModel, s: &DraftState, role: Option<Role>) -> DraftView {
        let advice = Advice {
            model,
            stub: true,
            opponent: None,
        };
        draft_view(s, advice, &champs(), role)
    }

    fn view(s: &DraftState) -> DraftView {
        view_with(&DraftModel::train(&[], &champs()), s, None)
    }

    #[test]
    fn an_empty_draft_highlights_blues_first_ban() {
        let v = view(&DraftState::new(S::Blue));
        assert_eq!(v.blue.bans.len(), 5);
        assert_eq!(v.red.picks.len(), 5);
        assert!(v.blue.bans[0].active);
        assert!(!v.red.bans[0].active);
        assert_eq!(v.blue.bans.iter().filter(|s| s.active).count(), 1);
        let t = v.turn.unwrap();
        assert_eq!(
            (t.side, t.kind, t.ours),
            (Side::Blue, ActionKind::Ban, true)
        );
        assert_eq!(t.text, "Blue ban 1 of 5");
        assert_eq!(v.suggestions.len(), SUGGESTIONS);
        assert_eq!(v.suggestions_for, Some(Side::Blue));
        assert!(!v.can_undo && !v.complete && v.stub);
    }

    #[test]
    fn red_can_draft_first() {
        let mut s = DraftState::new(S::Blue);
        s.arrange(S::Blue, false);
        let v = view(&s);
        assert!(!v.we_draft_first && v.red.first && !v.blue.first);
        assert!(v.red.bans[0].active);
        let t = v.turn.unwrap();
        assert_eq!((t.text.as_str(), t.ours), ("Red ban 1 of 5", false));
        assert_eq!(v.suggestions_for, Some(Side::Red));
    }

    #[test]
    fn slots_fill_in_order_and_names_are_resolved() {
        let mut s = DraftState::new(S::Blue);
        s.apply(S::Blue, K::Ban, id("MonkeyKing")).unwrap();
        s.apply(S::Red, K::Ban, id("Ahri")).unwrap();
        let v = view(&s);
        assert_eq!(v.blue.bans[0].champion.as_deref(), Some("MonkeyKing"));
        assert_eq!(v.blue.bans[0].name.as_deref(), Some("Wukong"));
        assert_eq!(v.red.bans[0].name.as_deref(), Some("Ahri"));
        assert!(v.blue.bans[1].active);
        assert!(v.can_undo);
    }

    #[test]
    fn a_skipped_ban_fills_its_slot_without_a_champion() {
        let mut s = DraftState::new(S::Blue);
        s.skip_ban(S::Blue).unwrap();
        s.apply(S::Red, K::Ban, id("Ahri")).unwrap();
        let v = view(&s);
        let b = &v.blue.bans[0];
        assert_eq!(
            (b.champion.as_deref(), b.name.as_deref()),
            (None, Some("No ban"))
        );
        assert!(!b.active);
        assert_eq!(v.red.bans[0].champion.as_deref(), Some("Ahri"));
        assert!(v.blue.bans[1].active);
    }

    #[test]
    fn picks_are_suggested_for_any_open_role_or_the_chosen_one() {
        // Garen only plays top in this game, and Jinx bot.
        let mut played = crate::testing::game(1, "LCS", "2026-01-01", "A", "B", S::Blue);
        let garen_and_jinx = [("Garen", Role::Top), ("Jinx", Role::Bot)];
        for (p, (champion, role)) in played.participants.iter_mut().zip(garen_and_jinx) {
            p.champion = id(champion);
            p.role = Some(role);
        }
        let model = DraftModel::train(&[played], &champs());
        let mut s = DraftState::new(S::Blue);
        let play = |s: &mut DraftState, names: &[&str]| {
            for c in names {
                let t = s.next_turn().unwrap();
                s.apply(t.side, t.kind, id(c)).unwrap();
            }
        };
        play(&mut s, &["Ahri", "Zed", "Zyra", "Zoe", "Zac", "Yone"]);
        let v = view_with(&model, &s, Some(Role::Bot));
        assert_eq!(v.suggestion_role, Some(Role::Bot));
        let names: Vec<_> = v.suggestions.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Jinx"]);
        assert_eq!(view_with(&model, &s, None).suggestions.len(), SUGGESTIONS);

        // Blue takes Garen, Red picks twice, and it's Blue again.
        play(&mut s, &["Garen", "Vi", "Lux"]);
        let v = view_with(&model, &s, Some(Role::Top));
        assert_eq!(v.suggestion_role, None, "their top is taken");
        assert_eq!(v.open_roles.len(), 4);
        assert!(!v.open_roles.contains(&Role::Top));
        // No role to choose while banning.
        assert!(view(&DraftState::new(S::Blue)).open_roles.is_empty());
    }

    #[test]
    fn suggestions_never_include_taken_champions() {
        let mut s = DraftState::new(S::Blue);
        let c = champs();
        let model = DraftModel::train(&[], &c);
        let first = model.suggest_bans(&s, 1)[0].champion.clone();
        s.apply(S::Blue, K::Ban, first.clone()).unwrap();
        let v = view(&s);
        assert!(v.suggestions.iter().all(|x| x.champion != first.0));
    }

    #[test]
    fn enemy_turn_suggestions_are_for_the_enemy() {
        let mut s = DraftState::new(S::Blue);
        s.apply(S::Blue, K::Ban, id("Ahri")).unwrap();
        let v = view(&s);
        assert_eq!(v.suggestions_for, Some(Side::Red));
        assert!(!v.turn.unwrap().ours);
    }

    #[test]
    fn a_finished_draft_is_complete_with_no_suggestions() {
        let mut s = DraftState::new(S::Blue);
        let ids: Vec<ChampionId> = champs().all().take(20).map(|c| c.id.clone()).collect();
        for c in ids {
            let t = s.next_turn().unwrap();
            s.apply(t.side, t.kind, c).unwrap();
        }
        let v = view(&s);
        assert!(v.complete);
        assert!(v.turn.is_none());
        assert!(v.suggestions.is_empty());
        assert!(v
            .blue
            .picks
            .iter()
            .all(|p| p.champion.is_some() && !p.active));
    }

    #[test]
    fn evidence_lines_read_like_the_spec() {
        let c = champs();
        let e = |kind, value, sample| Evidence {
            kind,
            value,
            sample,
        };
        let into = EvidenceKind::Into {
            champion: id("KSante"),
            games: 9,
        };
        let with = EvidenceKind::With {
            champion: id("Jinx"),
            games: 12,
        };
        assert_eq!(
            evidence_line(&e(EvidenceKind::Presence, 68.0, 100), &c),
            "Picked or banned in 68 of the latest 100 games"
        );
        assert_eq!(
            evidence_line(&e(into, 1.52, 41), &c),
            "Picked into K'Sante in 9 of 41 games, 1.5 times the usual rate"
        );
        assert_eq!(
            evidence_line(&e(with, 3.0, 30), &c),
            "Picked with Jinx in 12 of 30 games, 3.0 times the usual rate"
        );
        assert_eq!(
            evidence_line(&e(EvidenceKind::Flex, 3.0, 90), &c),
            "Flex pick: played in 3 roles, n = 90"
        );
        let picked_by = |wins, known_results| EvidenceKind::PickedBy {
            player: "Player B".into(),
            wins,
            known_results,
        };
        assert_eq!(
            evidence_line(&e(picked_by(8, 12), 12.0, 40), &c),
            "Player B picked it in 12 of 40 games, won 8"
        );
        assert_eq!(
            evidence_line(&e(picked_by(8, 11), 12.0, 40), &c),
            "Player B picked it in 12 of 40 games, won 8 of the 11 with a known result"
        );
        assert_eq!(
            evidence_line(&e(EvidenceKind::BannedByTeam, 14.0, 40), &c),
            "They banned it in 14 of 40 games"
        );
        assert_eq!(
            evidence_line(&e(picked_by(0, 0), 2.0, 5), &c),
            "Player B picked it in 2 of 5 games"
        );
    }
}

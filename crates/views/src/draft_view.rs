//! Draft screen view model: a `DraftState` plus the draft model → two columns of
//! ban/pick slots, the current turn, and the top-5 suggestions with evidence lines.

use crate::reasons::{suggestion_view, SuggestionView};
use crate::team_view::TeamView;
use champions::Champions;
use core_model::{ActionKind, ChampionId, DraftAction, Role, Side};
use draft_engine::{is_skipped_ban, DraftModel, DraftState, Teams, Turn};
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
    /// The day of the latest game behind the suggestions, in days since 1970-01-01; `None`
    /// without games.
    pub latest_game: Option<i32>,
    /// The series this draft belongs to.
    pub series: Option<SeriesView>,
    /// Our team, once there is one in the match data or one was chosen.
    pub us: Option<TeamView>,
    /// The team this draft prepares for.
    pub opponent: Option<TeamView>,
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
    /// Every game was played, or, outside a scrim, a team has won the majority.
    pub over: bool,
    /// Before the first ban of a later game: whether we choose a side or the draft order
    /// (we lost the last game) or they do. `None` otherwise, and in a scrim.
    pub we_choose: Option<bool>,
    /// How likely we are to win it from here, when both teams are known.
    pub chance: Option<ChanceView>,
    /// Practice games: all `best_of` of them are played.
    pub scrim: bool,
    /// Finished games that aren't saved as scrims, or were changed since.
    pub unsaved: Vec<u8>,
    /// At least one game of it was saved.
    pub saved: bool,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ChanceView {
    /// From 1 to 99.
    pub percent: u8,
    /// The same as a sentence, and what it goes by.
    pub text: String,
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

pub(crate) fn side_view(
    s: &DraftState,
    next: Option<Turn>,
    side: Side,
    champions: &Champions,
) -> SideView {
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
    pub teams: Teams<'a>,
}

/// The Draft screen. `role` narrows pick suggestions to one role.
pub fn draft_view(
    s: &DraftState,
    advice: Advice<'_>,
    champions: &Champions,
    role: Option<Role>,
) -> DraftView {
    let Advice { model, stub, teams } = advice;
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
            ActionKind::Ban => model.suggest_bans_knowing(&theirs, teams, SUGGESTIONS),
            ActionKind::Pick => {
                open_roles = model.open_roles(s, t.side);
                suggestion_role = role.filter(|r| open_roles.contains(r));
                model.suggest_picks_knowing(&theirs, teams, suggestion_role, SUGGESTIONS)
            }
        };
    }
    let first = list.first().map_or(1.0, |s| s.score);
    let suggestions = list
        .iter()
        .map(|s| suggestion_view(s, first, champions))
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
        latest_game: model.latest_game(),
        series: None,
        us: None,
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
            teams: Teams::default(),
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
    fn the_day_of_the_latest_game_behind_the_suggestions_is_told() {
        let empty = DraftState::new(S::Blue);
        assert_eq!(view(&empty).latest_game, None, "no games behind them");
        let games = ["2026-10-03", "2026-10-12"]
            .map(|date| crate::testing::game(1, "LCS", date, "A", "B", S::Blue));
        let model = DraftModel::train(&games, &champs());
        let v = view_with(&model, &empty, None);
        assert_eq!(v.latest_game, core_model::day("2026-10-12"));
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
}

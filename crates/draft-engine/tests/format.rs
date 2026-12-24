//! The draft order and the sandbox (apply / undo).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use core_model::{ActionKind, ChampionId, Side};
use draft_engine::{is_skipped_ban, DraftError, DraftState, Turn, NO_BAN};

fn c(id: &str) -> ChampionId {
    ChampionId(id.into())
}

/// Fills `n` actions following `next_turn()`, using invented champion ids.
fn filled(n: usize) -> DraftState {
    let mut s = DraftState::new(Side::Blue);
    for i in 0..n {
        let t = s.next_turn().expect("turn");
        s.apply(t.side, t.kind, c(&format!("Champ{i}")))
            .expect("apply");
    }
    s
}

fn seq() -> Vec<(Side, ActionKind)> {
    let mut s = DraftState::new(Side::Blue);
    let mut out = Vec::new();
    while let Some(Turn { side, kind, .. }) = s.next_turn() {
        out.push((side, kind));
        s.apply(side, kind, c(&format!("Champ{}", out.len())))
            .unwrap();
    }
    out
}

#[test]
fn pro_draft_sequence() {
    use ActionKind::{Ban as X, Pick as P};
    use Side::{Blue as B, Red as R};
    let expected = vec![
        (B, X),
        (R, X),
        (B, X),
        (R, X),
        (B, X),
        (R, X),
        (B, P),
        (R, P),
        (R, P),
        (B, P),
        (B, P),
        (R, P),
        (R, X),
        (B, X),
        (R, X),
        (B, X),
        (R, P),
        (B, P),
        (B, P),
        (R, P),
    ];
    assert_eq!(seq(), expected);
}

/// Since 2026 side and draft order are chosen separately: red may draft first.
#[test]
fn either_side_can_draft_first() {
    let mut s = DraftState::new(Side::Blue);
    assert_eq!((s.first, s.we_draft_first()), (Side::Blue, true));
    s.arrange(Side::Blue, false);
    assert_eq!((s.first, s.we_draft_first()), (Side::Red, false));
    let blue_first = seq();
    let mut red_first = Vec::new();
    while let Some(t) = s.next_turn() {
        red_first.push((t.side.opponent(), t.kind));
        s.apply(t.side, t.kind, c(&format!("Champ{}", red_first.len())))
            .unwrap();
    }
    assert_eq!(red_first, blue_first, "the same order, sides swapped");
}

#[test]
fn rearranging_keeps_what_was_entered() {
    // We're blue and draft first: our ban, theirs, ours.
    let mut s = filled(3);
    let champions = |s: &DraftState| -> Vec<_> {
        let ours = s.actions.iter().map(|a| a.side == s.our_side);
        ours.zip(s.actions.iter().map(|a| a.champion.0.clone()))
            .collect()
    };
    let before = champions(&s);
    // We turn out to be on red, still drafting first: our bans stay ours.
    s.arrange(Side::Red, true);
    assert_eq!((s.our_side, s.first), (Side::Red, Side::Red));
    assert_eq!(champions(&s), before);
    assert_eq!(s.actions[0].side, Side::Red);
    // They draft first after all: the first ban was theirs.
    s.arrange(Side::Red, false);
    let swapped: Vec<_> = before.iter().map(|(ours, c)| (!ours, c.clone())).collect();
    assert_eq!(champions(&s), swapped);
    // And the draft goes on from there.
    assert_eq!(s.next_turn().unwrap().side, Side::Red);
}

#[test]
fn next_turn_after_n_actions() {
    let t = filled(9).next_turn().unwrap();
    assert_eq!((t.side, t.kind, t.seq), (Side::Blue, ActionKind::Pick, 9));
    let t = filled(12).next_turn().unwrap();
    assert_eq!((t.side, t.kind), (Side::Red, ActionKind::Ban));
    assert!(filled(20).next_turn().is_none());
}

#[test]
fn apply_rejects_wrong_turn_and_unavailable() {
    let mut s = DraftState::new(Side::Blue);
    assert!(matches!(
        s.apply(Side::Red, ActionKind::Ban, c("Ahri")),
        Err(DraftError::WrongTurn { .. })
    ));
    s.apply(Side::Blue, ActionKind::Ban, c("Ahri")).unwrap();
    assert!(matches!(
        s.apply(Side::Red, ActionKind::Ban, c("Ahri")),
        Err(DraftError::Unavailable(_))
    ));
    s.locked.insert(c("Zed"));
    assert!(matches!(
        s.apply(Side::Red, ActionKind::Ban, c("Zed")),
        Err(DraftError::Unavailable(_))
    ));
    let mut done = filled(20);
    assert!(matches!(
        done.apply(Side::Blue, ActionKind::Pick, c("Nope")),
        Err(DraftError::Complete)
    ));
}

#[test]
fn apply_then_undo_restores_state() {
    let mut s = filled(7);
    let before = s.clone();
    let t = s.next_turn().unwrap();
    let action = s.apply(t.side, t.kind, c("Ahri")).unwrap();
    assert_eq!(action.seq, 7);
    assert_eq!(action.champion, c("Ahri"));
    assert_eq!(s.undo(), Some(action));
    assert_eq!(s, before);
    let mut empty = DraftState::new(Side::Blue);
    assert_eq!(empty.undo(), None);
}

#[test]
fn state_round_trips_through_serde() {
    let s = filled(12);
    let json = serde_json::to_string(&s).unwrap();
    let back: DraftState = serde_json::from_str(&json).unwrap();
    assert_eq!(back, s);
}

#[test]
fn a_skipped_ban_advances_only_on_a_ban_turn() {
    let mut s = filled(5);
    let t = s.next_turn().unwrap();
    assert_eq!((t.side, t.kind), (Side::Red, ActionKind::Ban));
    let skip = s.skip_ban(Side::Red).unwrap();
    assert_eq!(skip.seq, 5);
    assert_eq!(skip.champion, c(NO_BAN));
    let t = s.next_turn().unwrap();
    assert_eq!((t.seq, t.side, t.kind), (6, Side::Blue, ActionKind::Pick));
    assert!(matches!(
        s.skip_ban(Side::Blue),
        Err(DraftError::WrongTurn { .. })
    ));
    // It takes no champion out of the draft.
    assert!(!s.is_unavailable(&c(NO_BAN)));
    assert_eq!(s.undo(), Some(skip));
    assert_eq!(s.next_turn().unwrap().seq, 5);
}

#[test]
fn a_pick_needs_a_champion() {
    let mut s = filled(6);
    assert_eq!(
        s.apply(Side::Blue, ActionKind::Pick, c(NO_BAN)),
        Err(DraftError::NoChampion)
    );
    // Applying an empty ban is the same as skipping it.
    let mut s = filled(0);
    let a = s.apply(Side::Blue, ActionKind::Ban, c(NO_BAN)).unwrap();
    assert!(is_skipped_ban(&a));
}

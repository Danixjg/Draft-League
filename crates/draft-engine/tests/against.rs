//! Suggestions against a known opponent: their habits as evidence, and in the
//! ranking when the weights say so.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::{ActionKind, DraftFormat, GameRecord, Role, Side, TeamId};
use draft_engine::{
    DraftModel, DraftState, EvidenceKind, Opponent, OpponentProfile, Suggestion, Weights,
};
use synth::*;

const ALL: usize = 200;
/// X's picks: Taliyah mid is rare in the synthetic meta.
const X: [&str; 5] = ["Aatrox", "Vi", "Taliyah", "Jinx", "Rell"];
const Y: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
/// X bans Ezreal, which few others do.
const X_BANS: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const Y_BANS: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];

fn model(pool: f32, ban_habit: f32) -> DraftModel {
    let w = Weights {
        pool,
        ban_habit,
        ..Weights::default()
    };
    DraftModel::train(&games(200, 1, &meta()), &Champions::load_bundled().unwrap()).with_weights(w)
}

/// X's profile after `n` games with the same draft.
fn profile(n: usize) -> OpponentProfile {
    let games: Vec<GameRecord> = (0..n)
        .map(|i| {
            exact_game(
                &format!("x{i}"),
                1,
                ["X", "Y"],
                [X, Y],
                [X_BANS, Y_BANS],
                Some(Side::Blue),
            )
        })
        .collect();
    let refs: Vec<&GameRecord> = games.iter().collect();
    OpponentProfile::build(&refs, &TeamId("X".into())).unwrap()
}

fn on(side: Side, profile: &OpponentProfile) -> Option<Opponent<'_>> {
    Some(Opponent { side, profile })
}

fn rank(list: &[Suggestion], champ: &str) -> usize {
    list.iter().position(|s| s.champion == c(champ)).unwrap()
}

fn score(list: &[Suggestion], champ: &str) -> f32 {
    list[rank(list, champ)].score
}

fn draft(our_side: Side) -> DraftState {
    DraftState::new(DraftFormat::Tournament, our_side)
}

/// `(champion, score)` of a list, without evidence.
fn ranking(list: &[Suggestion]) -> Vec<(String, f32)> {
    list.iter()
        .map(|s| (s.champion.0.clone(), s.score))
        .collect()
}

#[test]
fn with_weights_at_zero_an_opponent_changes_no_ranking() {
    let (m, p, s) = (model(0.0, 0.0), profile(30), draft(Side::Blue));
    for side in [Side::Blue, Side::Red] {
        assert_eq!(
            ranking(&m.suggest_bans_against(&s, on(side, &p), ALL)),
            ranking(&m.suggest_bans(&s, ALL))
        );
        assert_eq!(
            ranking(&m.suggest_picks_against(&s, on(side, &p), None, ALL)),
            ranking(&m.suggest_picks(&s, None, ALL))
        );
    }
}

#[test]
fn our_bans_rise_for_what_their_players_pick() {
    let (m, p, s) = (model(2.0, 0.0), profile(30), draft(Side::Blue));
    let before = m.suggest_bans(&s, ALL);
    let after = m.suggest_bans_against(&s, on(Side::Red, &p), ALL);
    assert!(rank(&after, "Taliyah") < rank(&before, "Taliyah"));
    let gain = score(&after, "Taliyah") - score(&before, "Taliyah");
    assert!((gain - 2.0 * 30.0 / 40.0).abs() < 1e-4, "{gain}");
    assert_eq!(score(&after, "Orianna"), score(&before, "Orianna"));
}

#[test]
fn a_pool_stops_counting_once_that_role_is_filled() {
    let (m, p) = (model(2.0, 0.0), profile(30));
    let mut s = draft(Side::Blue);
    // Their mid (Azir only plays mid in this meta) is already picked.
    for t in s.remaining_turns() {
        if s.count(Side::Red, ActionKind::Pick) == 1 {
            break;
        }
        let id = match (t.kind, t.side) {
            (ActionKind::Pick, Side::Red) => "Azir",
            (ActionKind::Pick, Side::Blue) => "Gnar",
            (ActionKind::Ban, _) => ["Zed", "Zyra", "Zoe", "Zac", "Yasuo", "Yone"][t.seq as usize],
        };
        s.apply(t.side, t.kind, c(id)).unwrap();
    }
    assert_eq!(
        score(
            &m.suggest_bans_against(&s, on(Side::Red, &p), ALL),
            "Taliyah"
        ),
        score(&m.suggest_bans(&s, ALL), "Taliyah")
    );
}

#[test]
fn a_few_games_move_a_champion_less_than_many_at_the_same_rate() {
    let (m, s) = (model(2.0, 0.0), draft(Side::Blue));
    let gain = |n| {
        let p = profile(n);
        score(
            &m.suggest_bans_against(&s, on(Side::Red, &p), ALL),
            "Taliyah",
        )
    };
    assert!(gain(3) < gain(30));
}

#[test]
fn the_sides_mirror() {
    let (m, p) = (model(2.0, 1.0), profile(30));
    let blue = m.suggest_bans_against(&draft(Side::Blue), on(Side::Red, &p), ALL);
    let red = m.suggest_bans_against(&draft(Side::Red), on(Side::Blue, &p), ALL);
    assert_eq!(blue, red);
}

#[test]
fn their_likely_bans_follow_their_habits_not_their_pools() {
    let (m, p) = (model(2.0, 2.0), profile(30));
    // Their turn: the App scores it with `our_side` set to their side.
    let s = draft(Side::Red);
    let before = m.suggest_bans(&s, ALL);
    let after = m.suggest_bans_against(&s, on(Side::Red, &p), ALL);
    let gain = score(&after, "Ezreal") - score(&before, "Ezreal");
    assert!((gain - 2.0 * 30.0 / 40.0).abs() < 1e-4, "{gain}");
    assert_eq!(score(&after, "Taliyah"), score(&before, "Taliyah"));
    let e = &after[rank(&after, "Ezreal")].evidence[0];
    assert_eq!(
        (&e.kind, e.value, e.sample),
        (&EvidenceKind::BannedByTeam, 30.0, 30)
    );
}

#[test]
fn their_likely_picks_follow_their_pools_and_ours_do_not() {
    let (m, p, s) = (model(2.0, 2.0), profile(30), draft(Side::Red));
    let before = m.suggest_picks(&s, None, ALL);
    let theirs = m.suggest_picks_against(&s, on(Side::Red, &p), None, ALL);
    assert!(score(&theirs, "Taliyah") > score(&before, "Taliyah"));
    let ours = m.suggest_picks_against(&s, on(Side::Blue, &p), None, ALL);
    assert_eq!(ours, before);
}

#[test]
fn evidence_names_the_player_first_even_when_the_ranking_ignores_them() {
    let (m, mut p, s) = (model(0.0, 0.0), profile(12), draft(Side::Blue));
    let bans = m.suggest_bans_against(&s, on(Side::Red, &p), ALL);
    let e = &bans[rank(&bans, "Taliyah")].evidence[0];
    let by = |player: &str| EvidenceKind::PickedBy {
        player: player.into(),
        wins: 12,
        known_results: 12,
    };
    assert_eq!((&e.kind, e.value, e.sample), (&by("X Mid"), 12.0, 12));
    assert!(bans[rank(&bans, "Orianna")]
        .evidence
        .iter()
        .all(|e| !matches!(e.kind, EvidenceKind::PickedBy { .. })));

    // A flex pick two of their players use names both.
    let flex = exact_game(
        "x99",
        1,
        ["X", "Y"],
        [["Aatrox", "Taliyah", "Ahri", "Jinx", "Rell"], Y],
        [X_BANS, Y_BANS],
        None,
    );
    let mid = exact_game("x98", 1, ["X", "Y"], [X, Y], [X_BANS, Y_BANS], None);
    p = OpponentProfile::build(&[&mid, &flex], &TeamId("X".into())).unwrap();
    let bans = m.suggest_bans_against(&s, on(Side::Red, &p), ALL);
    let names: Vec<_> = bans[rank(&bans, "Taliyah")]
        .evidence
        .iter()
        .filter_map(|e| match &e.kind {
            EvidenceKind::PickedBy { player, .. } => Some(player.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, vec!["X Jungle", "X Mid"]);
}

#[test]
fn the_pick_plan_expects_them_to_take_what_they_play() {
    let p = profile(40);
    let mut s = draft(Side::Red);
    s.our_players = vec![draft_engine::PlayerSlot {
        pick_slot: 1,
        role: Role::Mid,
        pool: Some(vec![c("Taliyah")]),
    }];
    let m = model(4.0, 0.0);
    let risk = |plan: draft_engine::PickPlan| plan.picks[0].p_taken;
    let known = risk(m.plan_pick_order_against(&s, on(Side::Blue, &p)));
    assert!(known > risk(m.plan_pick_order(&s)), "{known}");
}

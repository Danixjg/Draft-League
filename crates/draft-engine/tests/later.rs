//! What a team's players are likely to pick in the next games of a series.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::ActionKind::{Ban, Pick};
use core_model::{ChampionId, GameRecord, Role, Side, TeamId};
use draft_engine::{DraftModel, DraftState, TeamProfile, Teams};
use synth::*;

/// X's mid plays Taliyah, which few others do.
const X: [&str; 5] = ["Aatrox", "Vi", "Taliyah", "Jinx", "Rell"];
const Y: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const BANS: [[&str; 5]; 2] = [
    ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"],
    ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"],
];

fn model() -> DraftModel {
    DraftModel::train(&games(200, 1, &meta()), &Champions::load_bundled().unwrap())
}

fn profile(team: &str) -> TeamProfile {
    let games: Vec<GameRecord> = (0..30)
        .map(|n| exact_game(&format!("x{n}"), 1, ["X", "Y"], [X, Y], BANS, None))
        .collect();
    let refs: Vec<&GameRecord> = games.iter().collect();
    TeamProfile::build(&refs, &TeamId(team.into())).unwrap()
}

/// The odds of blue's `role`, `ahead` games after the one on screen.
fn odds(s: &DraftState, teams: Teams<'_>, role: Role, ahead: u8) -> Vec<(ChampionId, f32)> {
    let m = model();
    let list = m.next_games(s, teams).odds(Side::Blue, role, ahead);
    list.into_iter().map(|(c, p)| (c.clone(), p)).collect()
}

fn of(list: &[(ChampionId, f32)], champion: &str) -> f32 {
    let found = list.iter().find(|(c, _)| *c == ChampionId(champion.into()));
    found.map_or(0.0, |(_, p)| *p)
}

/// The first `n` actions of a draft in which blue drafts X's champions.
fn after(n: usize) -> DraftState {
    let g = exact_game("now", 1, ["X", "Y"], [X, Y], BANS, None);
    let mut s = DraftState::new(Side::Blue);
    for a in g.draft.actions.into_iter().take(n) {
        s.apply(a.side, a.kind, a.champion).unwrap();
    }
    s
}

#[test]
fn players_are_expected_on_their_own_champions() {
    let x = profile("X");
    let empty = DraftState::new(Side::Blue);
    let known = odds(&empty, Teams::new(Side::Blue, Some(&x), None), Role::Mid, 0);
    let unknown = odds(&empty, Teams::default(), Role::Mid, 0);
    assert_eq!(known[0].0, ChampionId("Taliyah".into()));
    assert!(of(&known, "Taliyah") > 2.0 * of(&unknown, "Taliyah"));
    for list in [&known, &unknown] {
        assert!((list.iter().map(|(_, p)| p).sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(list.windows(2).all(|w| w[0].1 >= w[1].1), "best first");
    }
}

#[test]
fn a_pick_is_gone_for_the_next_game_and_a_ban_is_not() {
    let x = profile("X");
    let s = after(20);
    assert!(s.next_turn().is_none());
    let next = |role| odds(&s, Teams::new(Side::Blue, Some(&x), None), role, 1);
    for (role, picked) in [(Role::Mid, "Taliyah"), (Role::Mid, "Azir")] {
        assert_eq!(of(&next(role), picked), 0.0, "{picked}");
    }
    assert!(of(&next(Role::Mid), "Syndra") > 0.05, "only banned");
    let mut locked = DraftState::new(Side::Blue);
    locked.locked.insert(ChampionId("Taliyah".into()));
    assert_eq!(
        of(&odds(&locked, Teams::default(), Role::Mid, 2), "Taliyah"),
        0.0
    );
}

#[test]
fn a_champion_everybody_wants_is_less_likely_the_more_games_come_first() {
    let empty = DraftState::new(Side::Blue);
    let now = odds(&empty, Teams::default(), Role::Mid, 0);
    let favourite = now[0].0 .0.as_str();
    let chance = |ahead| of(&odds(&empty, Teams::default(), Role::Mid, ahead), favourite);
    let [now, next, last] = [0, 1, 2].map(chance);
    assert!(
        now > 1.05 * next && next > 1.05 * last,
        "{now} {next} {last}"
    );
}

#[test]
fn only_the_picks_still_to_come_can_take_a_champion() {
    // Before the draft, one of ten picks may take Syndra; once she is banned, none can.
    let teams = Teams::default();
    let before = of(&odds(&after(0), teams, Role::Mid, 1), "Syndra");
    let mut s = DraftState::new(Side::Blue);
    s.apply(Side::Blue, Ban, ChampionId("Syndra".into()))
        .unwrap();
    let banned = of(&odds(&s, teams, Role::Mid, 1), "Syndra");
    assert!(banned > 1.2 * before, "{banned} {before}");
    // After the last pick the next game is as open as it will be when it starts.
    let done = after(20);
    let mut next = DraftState::new(Side::Blue);
    let picks = done.actions.iter().filter(|a| a.kind == Pick);
    next.locked = picks.map(|a| a.champion.clone()).collect();
    for (ahead, from_start) in [(1, 0), (2, 1)] {
        let seen = odds(&done, teams, Role::Top, ahead);
        let real = odds(&next, teams, Role::Top, from_start);
        assert!((of(&seen, "Jax") - of(&real, "Jax")).abs() < 1e-4);
    }
}

#[test]
fn how_much_popularity_and_habit_count_is_learned() {
    // Every player follows the meta, so what everybody picks is what counts.
    let base = Champions::load_bundled().unwrap();
    let [everybody, player] = draft_engine::learn_weights(&games(300, 3, &meta()), &base).next;
    assert!(everybody + player > 0.5, "{everybody} {player}");
}

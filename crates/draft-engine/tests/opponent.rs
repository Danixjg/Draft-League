//! An opponent's profile: lineup, champion pools and bans from their latest games.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use core_model::{GameRecord, PlayerId, Role, Side, TeamId};
use draft_engine::{OpponentProfile, PlayerPool, POOL_GAMES};
use synth::*;

const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const BANS_A: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const BANS_B: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];

/// Game `n` of "X" (blue, picking `x`) against "Y".
fn x_vs_y(n: usize, x: [&str; 5], winner: Option<Side>) -> GameRecord {
    exact_game(
        &format!("s{n}"),
        1,
        ["X", "Y"],
        [x, B],
        [BANS_A, BANS_B],
        winner,
    )
}

fn profile(games: &[GameRecord], team: &str) -> Option<OpponentProfile> {
    let refs: Vec<&GameRecord> = games.iter().collect();
    OpponentProfile::build(&refs, &TeamId(team.into()))
}

fn player(p: &OpponentProfile, role: Role) -> &PlayerPool {
    p.lineup().iter().find(|x| x.role == Some(role)).unwrap()
}

#[test]
fn counts_each_players_picks_and_wins_most_played_first() {
    let games = [
        x_vs_y(1, A, Some(Side::Blue)),
        x_vs_y(
            2,
            ["Aatrox", "Vi", "Syndra", "Jinx", "Rell"],
            Some(Side::Red),
        ),
        x_vs_y(3, A, Some(Side::Red)),
    ];
    let p = profile(&games, "X").unwrap();
    assert_eq!((p.name.as_str(), p.games()), ("Team X", 3));
    let roles: Vec<_> = p.lineup().iter().map(|x| x.role).collect();
    assert_eq!(roles, ROLES.map(Some), "in role order");
    let mid = player(&p, Role::Mid);
    assert_eq!((mid.name.as_str(), mid.games), ("X Mid", 3));
    let seen: Vec<_> = mid
        .champions
        .iter()
        .map(|e| (e.champion.0.as_str(), e.picks, e.wins))
        .collect();
    assert_eq!(seen, vec![("Ahri", 2, 1), ("Syndra", 1, 0)]);
}

#[test]
fn a_pick_without_a_known_result_is_not_a_loss() {
    let games = [x_vs_y(1, A, None), x_vs_y(2, A, Some(Side::Blue))];
    let p = profile(&games, "X").unwrap();
    let ahri = &player(&p, Role::Mid).champions[0];
    assert_eq!((ahri.picks, ahri.wins, ahri.known_results), (2, 1, 1));
}

#[test]
fn the_lineup_is_the_latest_games_and_pools_follow_the_player() {
    // "Z-Mid" played Orianna for Z, then joined X for its latest game.
    let old = exact_game(
        "s1",
        1,
        ["Z", "Y"],
        [["Jax", "Viego", "Orianna", "Ezreal", "Rakan"], B],
        [A, BANS_B],
        Some(Side::Blue),
    );
    let mut latest = x_vs_y(3, A, Some(Side::Blue));
    latest.participants[2].player = PlayerId("Z-Mid".into());
    latest.participants[2].name = "Z Mid".into();
    let p = profile(&[old, x_vs_y(2, A, Some(Side::Blue)), latest], "X").unwrap();
    let mid = player(&p, Role::Mid);
    assert_eq!((mid.player.0.as_str(), mid.games), ("Z-Mid", 2));
    let pool: Vec<_> = mid
        .champions
        .iter()
        .map(|e| e.champion.0.as_str())
        .collect();
    assert_eq!(pool, vec!["Ahri", "Orianna"]);
}

#[test]
fn only_the_latest_games_count() {
    let mut games = vec![x_vs_y(
        0,
        ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"],
        None,
    )];
    games.extend((1..=POOL_GAMES).map(|n| x_vs_y(n, A, None)));
    let p = profile(&games, "X").unwrap();
    assert_eq!(p.games(), 40);
    let mid = player(&p, Role::Mid);
    assert_eq!(
        (mid.games, mid.champions.len()),
        (40, 1),
        "Syndra is too old"
    );
}

#[test]
fn invalid_games_and_unknown_teams_have_no_profile() {
    let mut bad = x_vs_y(1, A, None);
    bad.game.valid = false;
    assert_eq!(profile(&[bad], "X"), None);
    assert_eq!(profile(&[x_vs_y(1, A, None)], "Nobody"), None);
}

#[test]
fn a_player_without_a_role_is_listed_last() {
    let mut g = x_vs_y(1, A, None);
    g.participants[2].role = None;
    let p = profile(&[g], "X").unwrap();
    assert_eq!(p.lineup().len(), 5);
    assert_eq!(p.lineup()[4].role, None);
    assert!(p.players_of(&c("Ahri"), &ROLES).is_empty());
}

#[test]
fn counts_the_teams_own_bans() {
    let games: Vec<_> = (0..10).map(|n| x_vs_y(n, A, None)).collect();
    let p = profile(&games, "X").unwrap();
    assert_eq!(p.bans(&c("Syndra")), 10);
    assert_eq!(p.bans(&c("Orianna")), 0, "Y banned it, not X");
}

#[test]
fn counts_what_other_teams_ban_against_them() {
    let games: Vec<_> = (0..10).map(|n| x_vs_y(n, A, None)).collect();
    let p = profile(&games, "X").unwrap();
    assert_eq!(p.banned_against(&c("Orianna")), 10);
    assert_eq!(p.banned_against(&c("Syndra")), 0, "their own ban");
}

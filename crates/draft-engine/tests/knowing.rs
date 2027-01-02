//! Suggestions for known teams: their players' picks as evidence and in the ranking.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::{ActionKind, GameRecord, Side, TeamId};
use draft_engine::{
    DraftModel, DraftState, EarlierBan, EvidenceKind, Suggestion, TeamProfile, Teams,
};
use synth::*;

const ALL: usize = 200;
/// X's picks: Taliyah mid is rare in the synthetic meta.
const X: [&str; 5] = ["Aatrox", "Vi", "Taliyah", "Jinx", "Rell"];
const Y: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
/// X bans Ezreal, which few others do.
const X_BANS: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
const Y_BANS: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];

fn model() -> DraftModel {
    DraftModel::train(&games(200, 1, &meta()), &Champions::load_bundled().unwrap())
}

/// Games of X with the same draft, on these dates.
fn games_of_x(dates: &[&str]) -> Vec<GameRecord> {
    dates
        .iter()
        .enumerate()
        .map(|(i, date)| {
            let teams = ["X", "Y"];
            let bans = [X_BANS, Y_BANS];
            let mut g = exact_game(&format!("x{i}"), 1, teams, [X, Y], bans, Some(Side::Blue));
            g.date = (*date).into();
            g
        })
        .collect()
}

fn profile_of(games: &[GameRecord]) -> TeamProfile {
    let refs: Vec<&GameRecord> = games.iter().collect();
    TeamProfile::build(&refs, &TeamId("X".into())).unwrap()
}

/// X's profile after `n` games on one day.
fn profile(n: usize) -> TeamProfile {
    profile_of(&games_of_x(&vec!["2026-01-01"; n]))
}

/// One known team.
fn on(side: Side, profile: &TeamProfile) -> Teams<'_> {
    Teams::new(side, Some(profile), None)
}

fn rank(list: &[Suggestion], champ: &str) -> usize {
    list.iter().position(|s| s.champion == c(champ)).unwrap()
}

fn score(list: &[Suggestion], champ: &str) -> f32 {
    list[rank(list, champ)].score
}

#[test]
fn our_bans_rise_for_what_their_players_pick() {
    let (m, p, s) = (model(), profile(30), DraftState::new(Side::Blue));
    let before = m.suggest_bans(&s, ALL);
    let after = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
    assert!(rank(&after, "Taliyah") < rank(&before, "Taliyah"));
    assert!(score(&after, "Taliyah") > 1.2 * score(&before, "Taliyah"));
}

#[test]
fn our_bans_rise_for_what_others_ban_against_them() {
    // Nobody at X plays Ezreal, and Y never bans him in the meta: only the bans differ.
    let (m, s) = (model(), DraftState::new(Side::Blue));
    let known = |bans: [&str; 5]| {
        let game = |n| {
            exact_game(
                &format!("x{n}"),
                1,
                ["X", "Y"],
                [X, Y],
                [X_BANS, bans],
                None,
            )
        };
        let p = profile_of(&(0..20).map(game).collect::<Vec<_>>());
        let list = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
        list[rank(&list, "Ezreal")].clone()
    };
    let (feared, usual) = (
        known(["Ezreal", "XinZhao", "Orianna", "Kaisa", "Alistar"]),
        known(Y_BANS),
    );
    assert!(feared.score > 1.2 * usual.score);
    let shown = |s: &Suggestion| {
        let of = |e: &&draft_engine::Evidence| e.kind == EvidenceKind::BannedAgainst;
        s.evidence.iter().find(of).map(|e| (e.value, e.sample))
    };
    assert_eq!((shown(&feared), shown(&usual)), (Some((20.0, 20)), None));
}

/// A second game, after one in which these were banned: blue's three first bans and two
/// last ones, then red's.
fn after_bans(ours: Side) -> DraftState {
    let mut s = DraftState::new(ours);
    for (side, bans) in [(Side::Blue, X_BANS), (Side::Red, Y_BANS)] {
        s.earlier_bans
            .extend(bans.iter().enumerate().map(|(i, b)| EarlierBan {
                champion: c(b),
                side,
                game: 1,
                late: i >= 3,
            }));
    }
    s
}

#[test]
fn a_team_is_likely_to_repeat_its_bans_in_a_series() {
    let m = model();
    let (first, second) = (DraftState::new(Side::Blue), after_bans(Side::Blue));
    let before = m.suggest_bans(&first, ALL);
    let after = m.suggest_bans(&second, ALL);
    for ban in X_BANS {
        assert!(score(&after, ban) > score(&before, ban), "{ban}");
    }
    for ban in Y_BANS {
        assert!(score(&after, ban) < score(&before, ban), "{ban} was red's");
    }
    // For red it is the other way round.
    let red = m.suggest_bans(&after_bans(Side::Red), ALL);
    assert!(score(&red, "Orianna") > score(&red, "Syndra"));
}

#[test]
fn a_repeated_ban_says_when_it_was_banned() {
    let mut s = after_bans(Side::Blue);
    s.earlier_bans.push(EarlierBan {
        champion: c("Syndra"),
        side: Side::Blue,
        game: 2,
        late: false,
    });
    let bans = model().suggest_bans(&s, ALL);
    let shown = |champ: &str| {
        let s = &bans[rank(&bans, champ)];
        s.evidence.iter().find_map(|e| match e.kind {
            EvidenceKind::BannedThisSeries { game } => Some((game, e.value, e.sample)),
            _ => None,
        })
    };
    assert_eq!(shown("Syndra"), Some((2, 2.0, 2)));
    assert_eq!(shown("Jax"), Some((1, 1.0, 2)));
    assert_eq!(shown("Orianna"), None, "the other team's ban");
}

#[test]
fn a_player_stops_counting_once_that_role_is_filled() {
    let (m, p) = (model(), profile(30));
    let mut s = DraftState::new(Side::Blue);
    // Their mid (Azir only plays mid in this meta) is already picked.
    while s.count(Side::Red, ActionKind::Pick) == 0 {
        let t = s.next_turn().unwrap();
        let id = match (t.kind, t.side) {
            (ActionKind::Pick, Side::Red) => "Azir",
            (ActionKind::Pick, Side::Blue) => "Gnar",
            (ActionKind::Ban, _) => ["Zed", "Zyra", "Zoe", "Zac", "Yasuo", "Yone"][t.seq as usize],
        };
        s.apply(t.side, t.kind, c(id)).unwrap();
    }
    let known = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
    let taliyah = &known[rank(&known, "Taliyah")];
    assert!(taliyah
        .evidence
        .iter()
        .all(|e| !matches!(e.kind, EvidenceKind::PickedBy { .. })));
    assert!(taliyah.score <= score(&m.suggest_bans(&s, ALL), "Taliyah"));
}

#[test]
fn few_or_old_games_move_a_champion_less() {
    let (m, s) = (model(), DraftState::new(Side::Blue));
    let gain = |p: &TeamProfile| {
        score(
            &m.suggest_bans_knowing(&s, on(Side::Red, p), ALL),
            "Taliyah",
        )
    };
    assert!(gain(&profile(3)) < gain(&profile(30)));
    // Half a year ago X played ten times; since then their mid only once, with Azir.
    let mut old = games_of_x(&["2025-07-01"; 10]);
    let recent = {
        let mut x = X;
        x[2] = "Ahri";
        let mut g = exact_game("last", 1, ["X", "Y"], [x, Y], [X_BANS, Y_BANS], None);
        g.date = "2026-01-01".into();
        g
    };
    old.push(recent.clone());
    let mut fresh = games_of_x(&["2025-12-20"; 10]);
    fresh.push(recent);
    assert!(gain(&profile_of(&old)) < gain(&profile_of(&fresh)));
}

#[test]
fn the_sides_mirror() {
    let (m, p) = (model(), profile(30));
    let bans = |ours, theirs| m.suggest_bans_knowing(&DraftState::new(ours), on(theirs, &p), ALL);
    assert_eq!(bans(Side::Blue, Side::Red), bans(Side::Red, Side::Blue));
}

#[test]
fn what_they_usually_ban_is_shown_but_moves_nothing() {
    let (m, p) = (model(), profile(30));
    // Their turn: the App scores it with `our_side` set to their side.
    let s = DraftState::new(Side::Red);
    let before = m.suggest_bans(&s, ALL);
    let after = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
    let ranking =
        |l: &[Suggestion]| -> Vec<_> { l.iter().map(|s| (s.champion.clone(), s.score)).collect() };
    assert_eq!(ranking(&after), ranking(&before));
    let e = &after[rank(&after, "Ezreal")].evidence[0];
    assert_eq!(
        (&e.kind, e.value, e.sample),
        (&EvidenceKind::BannedByTeam, 30.0, 30)
    );
}

#[test]
fn their_likely_picks_follow_their_players_and_ours_do_not() {
    let (m, p, s) = (model(), profile(30), DraftState::new(Side::Red));
    let before = m.suggest_picks(&s, None, ALL);
    let theirs = m.suggest_picks_knowing(&s, on(Side::Red, &p), None, ALL);
    assert!(score(&theirs, "Taliyah") > score(&before, "Taliyah"));
    let ours = m.suggest_picks_knowing(&s, on(Side::Blue, &p), None, ALL);
    assert_eq!(ours, before);
}

#[test]
fn both_teams_can_be_known() {
    let (m, x) = (model(), profile(30));
    let y = {
        let games = games_of_x(&["2026-01-01"; 30]);
        let refs: Vec<&GameRecord> = games.iter().collect();
        TeamProfile::build(&refs, &TeamId("Y".into())).unwrap()
    };
    let teams = Teams {
        blue: Some(&x),
        red: Some(&y),
    };
    // Red bans: for what blue's players pick, and it shows what red usually bans.
    let red = DraftState::new(Side::Red);
    let bans = m.suggest_bans_knowing(&red, teams, ALL);
    let score_of = |champ| score(&bans, champ);
    let alone = m.suggest_bans_knowing(&red, on(Side::Blue, &x), ALL);
    assert_eq!(score_of("Taliyah"), score(&alone, "Taliyah"));
    let kinds = |champ: &str| -> Vec<EvidenceKind> {
        let s = &bans[rank(&bans, champ)];
        s.evidence.iter().map(|e| e.kind.clone()).collect()
    };
    assert!(
        kinds("Orianna").contains(&EvidenceKind::BannedByTeam),
        "a ban of Y"
    );
    assert!(kinds("Taliyah")
        .iter()
        .any(|k| matches!(k, EvidenceKind::PickedBy { player, .. } if player == "X Mid")));
    // Each side picks what its own players play.
    let picks = |side| m.suggest_picks_knowing(&DraftState::new(side), teams, None, ALL);
    let (blue, red) = (picks(Side::Blue), picks(Side::Red));
    assert!(score(&blue, "Taliyah") > score(&red, "Taliyah"));
    assert!(score(&red, "Azir") > score(&blue, "Azir"));
}

#[test]
fn evidence_names_the_player_first() {
    let (m, mut p, s) = (model(), profile(12), DraftState::new(Side::Blue));
    let bans = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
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
    p = TeamProfile::build(&[&mid, &flex], &TeamId("X".into())).unwrap();
    let bans = m.suggest_bans_knowing(&s, on(Side::Red, &p), ALL);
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

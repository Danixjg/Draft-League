//! What moves a champion up the list, on invented games.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod synth;

use champions::Champions;
use core_model::{ActionKind, GameRecord, Role, Side};
use draft_engine::{DraftModel, DraftState, Evidence, EvidenceKind, Suggestion, NO_BAN};
use synth::*;

const ALL: usize = 200;
const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
const BANS: [[&str; 5]; 2] = [
    ["Zed", "Zyra", "Zoe", "Zac", "Yasuo"],
    ["Yone", "Yorick", "Yuumi", "Zeri", "Ziggs"],
];

fn base() -> Champions {
    Champions::load_bundled().unwrap()
}

fn model() -> DraftModel {
    DraftModel::train(&games(400, 7, &meta()), &base())
}

/// Game `n`, on `date`, between teams nobody asks about.
fn played(n: usize, date: &str, picks: [[&str; 5]; 2]) -> GameRecord {
    let mut g = exact_game(
        &format!("s{n}"),
        1,
        ["X", "Y"],
        picks,
        BANS,
        Some(Side::Blue),
    );
    g.date = date.into();
    g
}

fn with(mut picks: [&'static str; 5], role: usize, champion: &'static str) -> [&'static str; 5] {
    picks[role] = champion;
    picks
}

fn as_side(s: &DraftState, side: Side) -> DraftState {
    let mut s = s.clone();
    s.our_side = side;
    s
}

/// Plays `n` actions, each side taking its own top suggestion.
fn draft_after(n: usize, model: &DraftModel) -> DraftState {
    let mut s = DraftState::new(Side::Blue);
    for _ in 0..n {
        let t = s.next_turn().unwrap();
        let pick = match t.kind {
            ActionKind::Ban => model.suggest_bans(&as_side(&s, t.side), 1),
            ActionKind::Pick => model.suggest_picks(&as_side(&s, t.side), None, 1),
        };
        s.apply(t.side, t.kind, pick[0].champion.clone()).unwrap();
    }
    s
}

/// Six bans nobody misses, then `picks` in draft order.
fn draft_with(our_side: Side, picks: &[&str]) -> DraftState {
    let mut s = DraftState::new(our_side);
    let bans = ["Zed", "Yone", "Zyra", "Yorick", "Zoe", "Yuumi"];
    for x in bans.iter().chain(picks) {
        let t = s.next_turn().unwrap();
        s.apply(t.side, t.kind, c(x)).unwrap();
    }
    s
}

fn find<'a>(list: &'a [Suggestion], champion: &str) -> &'a Suggestion {
    list.iter().find(|s| s.champion == c(champion)).unwrap()
}

fn evidence<'a>(s: &'a Suggestion, kind: &EvidenceKind) -> Option<&'a Evidence> {
    s.evidence.iter().find(|e| &e.kind == kind)
}

#[test]
fn the_latest_games_count_most() {
    // Ahri was picked in thirty games two months ago, Syndra in ten this week.
    let mut g: Vec<_> = (0..30).map(|n| played(n, "2026-01-05", [A, B])).collect();
    g.extend((30..40).map(|n| played(n, "2026-03-05", [with(A, 2, "Syndra"), B])));
    let m = DraftModel::train(&g, &base());
    let mid = m.suggest_picks(&DraftState::new(Side::Blue), Some(Role::Mid), ALL);
    assert!(find(&mid, "Syndra").score > 2.0 * find(&mid, "Ahri").score);
}

#[test]
fn a_champion_is_judged_by_the_games_it_was_open_in() {
    // Orianna is banned in three games of four, and picked in every other one.
    let g: Vec<_> = (0..40)
        .map(|n| {
            let mut g = played(n, "2026-01-05", [A, B]);
            if n % 4 == 0 {
                g = played(n, "2026-01-05", [with(A, 2, "Orianna"), B]);
            } else {
                g.draft.actions[0].champion = c("Orianna");
            }
            g
        })
        .collect();
    let m = DraftModel::train(&g, &base());
    let mid = m.suggest_picks(&DraftState::new(Side::Blue), Some(Role::Mid), ALL);
    assert!(find(&mid, "Orianna").score > find(&mid, "Ahri").score);
}

#[test]
fn a_lock_of_the_series_does_not_count_as_unpopular() {
    // Azir is picked in every game 1, and locked in every game 2.
    let series = |n: usize| {
        let mut second = played(n, "2026-01-05", [A, with(B, 2, "Syndra")]);
        second.game.game_number = 2;
        [played(n, "2026-01-05", [A, B]), second]
    };
    let g: Vec<_> = (0..20).flat_map(series).collect();
    let m = DraftModel::train(&g, &base());
    let mid = m.suggest_picks(&DraftState::new(Side::Red), Some(Role::Mid), ALL);
    assert!(find(&mid, "Azir").score > 1.5 * find(&mid, "Syndra").score);
}

#[test]
fn a_pick_answers_the_lane_opponent_and_suits_the_lane_partner() {
    // Rell goes with Jinx and into Nautilus; Rakan with Varus and into Alistar.
    let g: Vec<_> = (0..60)
        .map(|n| match n % 2 {
            0 => played(n, "2026-01-05", [A, with(B, 3, "Ezreal")]),
            _ => played(
                n,
                "2026-01-05",
                [
                    with(with(A, 3, "Varus"), 4, "Rakan"),
                    with(with(B, 3, "Ezreal"), 4, "Alistar"),
                ],
            ),
        })
        .collect();
    let m = DraftModel::train(&g, &base());
    let support =
        |s: &DraftState| m.suggest_picks(&as_side(s, Side::Blue), Some(Role::Support), ALL);
    let ahead = |s: &DraftState| {
        let list = support(s);
        find(&list, "Rell").score / find(&list, "Rakan").score
    };
    let nothing = draft_with(Side::Blue, &["Aatrox", "Gnar", "Sejuani"]);
    assert!((ahead(&nothing) - 1.0).abs() < 0.1);
    let with_jinx = draft_with(Side::Blue, &["Jinx", "Gnar", "Sejuani"]);
    assert!(ahead(&with_jinx) > 1.5);
    let into_nautilus = draft_with(Side::Blue, &["Aatrox", "Nautilus", "Sejuani"]);
    assert!(ahead(&into_nautilus) > 1.5);

    let rell = |s: &DraftState, kind: EvidenceKind| {
        let list = support(s);
        let e = evidence(find(&list, "Rell"), &kind).map(|e| (e.value.round(), e.sample));
        (e, evidence(find(&list, "Rakan"), &kind).is_some())
    };
    // In all 30 games with Jinx, four times its share of all supports.
    let next_to = EvidenceKind::With {
        champion: c("Jinx"),
        games: 30,
    };
    assert_eq!(rell(&with_jinx, next_to), (Some((4.0, 30)), false));
    let into = EvidenceKind::Into {
        champion: c("Nautilus"),
        games: 30,
    };
    assert_eq!(rell(&into_nautilus, into), (Some((4.0, 30)), false));
}

#[test]
fn knows_every_valid_game_held_out_or_not() {
    let mut rng = Rng::new(1);
    let mut all = games(50, 3, &meta());
    for s in test_series(5) {
        all.push(game(&s, 1, true, &meta(), &mut rng));
    }
    all.push(game("invalid", 1, false, &meta(), &mut rng));
    assert_eq!(DraftModel::train(&all, &base()).games(), 55);
}

#[test]
fn knows_the_day_of_its_latest_game() {
    assert_eq!(DraftModel::train(&[], &base()).latest_game(), None);
    let mut all = games(3, 3, &meta());
    // Not in playing order, and the last one was called off.
    let dates = ["2026-10-12", "2026-10-03", "2026-10-20"];
    for (g, date) in all.iter_mut().zip(dates) {
        g.date = date.into();
    }
    all[2].game.valid = false;
    let known = DraftModel::train(&all, &base());
    assert_eq!(known.latest_game(), core_model::day("2026-10-12"));
}

#[test]
fn skipped_bans_are_not_champions() {
    let mut g = games(40, 3, &meta());
    for x in g.iter_mut() {
        x.draft.actions[0].champion = c(NO_BAN);
    }
    let m = DraftModel::train(&g, &base());
    assert!(m.stats(&c(NO_BAN)).is_none());
    assert!(!m.candidates().contains(&c(NO_BAN)));
}

#[test]
fn counts_picks_wins_and_roles() {
    let g = games(200, 11, &meta());
    let m = DraftModel::train(&g, &base());
    let azir = c("Azir");
    let picked = |g: &&GameRecord, won: bool| {
        g.draft.actions.iter().any(|a| {
            a.champion == azir && a.kind == ActionKind::Pick && (!won || g.winner == Some(a.side))
        })
    };
    let picks = g.iter().filter(|g| picked(g, false)).count();
    let wins = g.iter().filter(|g| picked(g, true)).count();
    let stats = m.stats(&azir).unwrap();
    assert_eq!((stats.picks as usize, stats.wins as usize), (picks, wins));
    assert!(m.role_share(&c("Poppy"), Role::Support) > 0.2);
}

#[test]
fn never_suggests_picked_banned_or_locked() {
    let m = model();
    let mut s = draft_after(9, &m);
    s.locked.insert(c("Orianna"));
    s.locked.insert(c("Jinx"));
    let gone: Vec<_> = s.actions.iter().map(|a| a.champion.clone()).collect();
    for sug in m
        .suggest_bans(&s, 50)
        .into_iter()
        .chain(m.suggest_picks(&s, None, 50))
        .chain(m.suggest_picks(&s, Some(Role::Mid), 50))
    {
        assert!(!gone.contains(&sug.champion), "{} was taken", sug.champion);
        assert!(
            !s.locked.contains(&sug.champion),
            "{} is locked",
            sug.champion
        );
    }
}

#[test]
fn every_suggestion_has_evidence_with_samples() {
    let m = model();
    let s = draft_after(8, &m);
    let all: Vec<_> = m
        .suggest_bans(&s, 5)
        .into_iter()
        .chain(m.suggest_picks(&s, None, 5))
        .collect();
    assert_eq!(all.len(), 10);
    for sug in &all {
        let presence = evidence(sug, &EvidenceKind::Presence).unwrap();
        assert_eq!(presence.sample, 100, "the latest games");
        assert!((1.0..=100.0).contains(&presence.value));
        assert!(evidence(sug, &EvidenceKind::Wins).is_some());
        let role = |e: &Evidence| matches!(e.kind, EvidenceKind::RoleShare(_));
        assert!(sug.evidence.iter().any(role));
    }
}

#[test]
fn scores_are_the_odds_of_each_champion_best_first() {
    let m = model();
    let s = draft_after(7, &m);
    for list in [
        m.suggest_bans(&s, ALL),
        m.suggest_picks(&s, None, ALL),
        m.suggest_picks(&s, Some(Role::Jungle), ALL),
    ] {
        assert!(list.windows(2).all(|w| w[0].score >= w[1].score));
        let all: f32 = list.iter().map(|x| x.score).sum();
        assert!((all - 1.0).abs() < 1e-3, "{all}");
    }
    assert_eq!(m.suggest_bans(&s, 7).len(), 7);
}

#[test]
fn says_which_role_it_is_for_first_and_then_the_others() {
    let m = model();
    let s = DraftState::new(Side::Blue);
    let roles = |champion: &str, role: Role| -> Vec<Role> {
        let list = m.suggest_picks(&s, Some(role), ALL);
        let kinds = find(&list, champion).evidence.iter().map(|e| &e.kind);
        kinds
            .filter_map(|k| match k {
                EvidenceKind::RoleShare(r) => Some(*r),
                _ => None,
            })
            .collect()
    };
    let poppy = roles("Poppy", Role::Support);
    assert_eq!(poppy, [Role::Support, Role::Top, Role::Jungle]);
    assert_eq!(roles("Azir", Role::Mid), [Role::Mid]);
}

#[test]
fn role_filter_only_returns_champions_played_in_role() {
    let m = model();
    let s = draft_after(6, &m);
    let jungle = m.suggest_picks(&s, Some(Role::Jungle), 10);
    assert!(!jungle.is_empty());
    for sug in &jungle {
        assert!(
            m.role_share(&sug.champion, Role::Jungle) > 0.0,
            "{}",
            sug.champion
        );
    }
}

#[test]
fn picks_are_for_roles_that_are_still_open() {
    let m = model();
    let s = draft_with(Side::Blue, &["Azir", "Gnar", "Sejuani"]);
    let top = m.suggest_picks(&s, None, 5);
    let mids = ["Orianna", "Syndra", "Ahri"];
    assert!(top.iter().all(|x| !mids.contains(&x.champion.0.as_str())));
}

#[test]
fn without_games_every_champion_is_equal() {
    let m = DraftModel::train(&[], &base());
    let list = m.suggest_picks(&DraftState::new(Side::Blue), None, ALL);
    assert_eq!(list.len(), base().all().count());
    assert!((list[0].score - list.last().unwrap().score).abs() < 1e-6);
}

#[test]
fn model_round_trips_and_training_is_deterministic() {
    let g = games(150, 9, &meta());
    let a = DraftModel::train(&g, &base());
    assert_eq!(a, DraftModel::train(&g, &base()));
    let bytes = a.to_bytes().unwrap();
    let back = DraftModel::from_bytes(&bytes).unwrap();
    assert_eq!(back, a);
    assert_eq!(back.to_bytes().unwrap(), bytes);
}

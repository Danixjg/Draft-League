//! Invented games for tests.

use core_model::{
    ActionKind, ChampionId, Course, Draft, DraftAction, GameId, GameRecord, GameRef, Participant,
    PlayerId, SeriesId, Side, TeamId, COURSE_STEP_S,
};

/// One game between two teams, won by `winner`, with a ban and a pick each: blue bans
/// Azir and picks K'Sante, red bans Ahri and picks Jinx.
pub fn game(n: u8, event: &str, date: &str, blue: &str, red: &str, winner: Side) -> GameRecord {
    let act = |seq: u8, side, kind, c: &str| DraftAction {
        seq,
        side,
        kind,
        champion: ChampionId(c.into()),
        team: None,
    };
    let player = |p: &str, side, c: &str| Participant {
        player: PlayerId(p.into()),
        name: p.into(),
        team: TeamId(if side == Side::Blue { blue } else { red }.into()),
        side,
        champion: ChampionId(c.into()),
        role: None,
    };
    GameRecord {
        game: GameRef {
            series_id: SeriesId(format!("s{n}")),
            game_id: GameId(format!("g{n}")),
            game_number: 1,
            session: 1,
            valid: true,
        },
        event: event.into(),
        date: date.into(),
        patch: None,
        teams: [
            (TeamId(blue.into()), format!("Team {blue}"), Side::Blue),
            (TeamId(red.into()), format!("Team {red}"), Side::Red),
        ],
        draft: Draft {
            actions: vec![
                act(0, Side::Blue, ActionKind::Ban, "Azir"),
                act(1, Side::Red, ActionKind::Ban, "Ahri"),
                act(2, Side::Blue, ActionKind::Pick, "KSante"),
                act(3, Side::Red, ActionKind::Pick, "Jinx"),
            ],
        },
        participants: vec![
            player("b1", Side::Blue, "KSante"),
            player("r1", Side::Red, "Jinx"),
        ],
        winner: Some(winner),
        firsts: vec![],
        course: Course::default(),
    }
}

/// A course of `length` seconds in which, at second `t`, each team has `2500 + 30·t` gold,
/// blue half of `lead(t)` more and red half of it less. No deaths or objectives.
pub fn course(length: u32, lead: impl Fn(u32) -> i32) -> Course {
    let mut written = [0i32; 2];
    let earned = (0..=length.div_ceil(COURSE_STEP_S))
        .map(|step| {
            let t = (step * COURSE_STEP_S).min(length);
            let (base, half) = (2500 + 30 * t as i32, lead(t) / 2);
            let gold = [base + half, base - half];
            std::array::from_fn(|side| {
                // Rounded to tens as the feed's is, and earned gold never goes down.
                let more = ((gold[side] + 5) / 10 - written[side]).max(0);
                written[side] += more;
                u16::try_from(more).unwrap_or(u16::MAX)
            })
        })
        .collect();
    Course {
        length,
        earned,
        ..Course::default()
    }
}

/// A whole draft of 20 invented turns: five bans and five picks a team, picks in the order
/// Top, Jungle, Mid, Bot, Support. `first` drafts first.
pub fn drafted_game(
    (series, number): (&str, u8),
    date: &str,
    teams: [&str; 2],
    picks: [[&str; 5]; 2],
    first: Side,
    winner: Option<Side>,
) -> GameRecord {
    const BANS: [[&str; 5]; 2] = [
        ["Zed", "Zyra", "Zoe", "Zac", "Yasuo"],
        ["Yone", "Yorick", "Yuumi", "Zeri", "Ziggs"],
    ];
    let mut g = game(1, "LCS", date, teams[0], teams[1], Side::Blue);
    g.game.series_id = SeriesId(series.into());
    g.game.game_id = GameId(format!("{series}-{number}"));
    g.game.game_number = number;
    g.winner = winner;
    let mut draft = draft_engine::DraftState::new(Side::Blue);
    draft.arrange(Side::Blue, first == Side::Blue);
    while let Some(turn) = draft.next_turn() {
        let team = usize::from(turn.side == Side::Red);
        let list = match turn.kind {
            ActionKind::Ban => BANS[team],
            ActionKind::Pick => picks[team],
        };
        let next = ChampionId(list[draft.count(turn.side, turn.kind)].into());
        if draft.apply(turn.side, turn.kind, next).is_err() {
            break;
        }
    }
    g.draft.actions = draft.actions;
    let sides = [Side::Blue, Side::Red];
    g.participants = sides
        .iter()
        .zip(teams)
        .zip(picks)
        .flat_map(|((side, team), picks)| {
            let roles = draft_engine::ROLES.into_iter().zip(picks);
            roles.map(move |(role, champion)| Participant {
                player: PlayerId(format!("{team}-{role:?}")),
                name: format!("{team} {role:?}"),
                team: TeamId(team.into()),
                side: *side,
                champion: ChampionId(champion.into()),
                role: Some(role),
            })
        })
        .collect();
    g
}

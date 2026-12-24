//! Invented games for tests.

use crate::scout::ScoutGame;
use core_model::{
    ActionKind, ChampionId, Draft, DraftAction, GameId, GameRecord, GameRef, Participant, PlayerId,
    SeriesId, Side, TeamId,
};

/// One game between two teams, won by `winner`, with a ban and a pick each: blue bans
/// Azir and picks K'Sante, red bans Ahri and picks Jinx.
pub fn game(n: u8, event: &str, date: &str, blue: &str, red: &str, winner: Side) -> ScoutGame {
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
    ScoutGame {
        record: GameRecord {
            game: GameRef {
                series_id: SeriesId(format!("s{n}")),
                game_id: GameId(format!("g{n}")),
                game_number: 1,
                session: 1,
                valid: true,
            },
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
        },
        event: event.into(),
        date: date.into(),
    }
}

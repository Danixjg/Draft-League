//! The Replay screen (specs/13-replay.md): a series that was played, turn by turn, with
//! what the app would have shown that day next to what the teams did.

use crate::draft_view::{name_of, DraftView, NO_BAN_NAME};
use crate::game_story::{game_story, GameStory};
use crate::models::Models;
use crate::sandbox::{Known, Sandbox};
use crate::scout::{self, GamesState, GamesStatus, TeamOption, HOME_TEAM};
use crate::team_view::{find_team, KnownTeam, TeamRef};
use champions::Champions;
use core_model::{ActionKind, ChampionId, DraftAction, GameRecord, Role, SeriesId, Side};
use draft_engine::{DraftModel, Turn, METRIC_K};
use serde::Serialize;

/// The series to choose from.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ReplayIndex {
    pub status: GamesStatus,
    pub teams: Vec<TeamOption>,
    /// The latest first.
    pub series: Vec<ReplayOption>,
    /// The team to open on, with its latest series.
    pub team: Option<String>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ReplayOption {
    pub id: String,
    pub event: String,
    pub date: String,
    pub teams: [TeamRef; 2],
    /// Games won, in the order of `teams`.
    pub wins: [u32; 2],
}

/// A series seen by one of its teams.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct Replay {
    pub event: String,
    pub date: String,
    pub us: TeamRef,
    pub them: TeamRef,
    /// Games we won, and they.
    pub wins: [u32; 2],
    /// How many games had been played before: all the app knows here.
    pub known_games: u32,
    pub games: Vec<ReplayGame>,
    pub bans: TopFive,
    pub picks: TopFive,
    pub picks_in_role: TopFive,
}

/// How often the real choice was among our five suggestions.
#[derive(Serialize, specta::Type, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TopFive {
    pub hits: u32,
    pub total: u32,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ReplayGame {
    pub number: u8,
    pub won: Option<bool>,
    /// The 20 turns, then the finished draft.
    pub turns: Vec<ReplayTurn>,
    pub bans: TopFive,
    pub picks: TopFive,
    /// Picks against the list for the role they were for.
    pub picks_in_role: TopFive,
    /// How the game went after the draft; `None` without its gold.
    pub story: Option<GameStory>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ReplayTurn {
    /// The Draft screen just before the choice.
    pub view: DraftView,
    /// `None` once the draft is complete.
    pub choice: Option<ReplayChoice>,
}

/// What a team really did.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ReplayChoice {
    pub ours: bool,
    /// `None` for a lost ban.
    pub champion: Option<String>,
    pub name: String,
    /// Its place in our list of everything that was open, from 1.
    pub place: Option<u32>,
    /// The role a pick was played in, and its place in our list for that role.
    pub role: Option<Role>,
    pub place_in_role: Option<u32>,
}

impl TopFive {
    fn add(&mut self, place: Option<u32>) {
        self.total += 1;
        self.hits += u32::from(place.is_some_and(|p| p as usize <= METRIC_K));
    }

    fn sum(all: impl Iterator<Item = Self>) -> Self {
        all.fold(Self::default(), |a, b| Self {
            hits: a.hits + b.hits,
            total: a.total + b.total,
        })
    }
}

/// The valid games of each series, series in playing order.
fn by_series(games: &[GameRecord]) -> Vec<Vec<&GameRecord>> {
    let same = |a: &GameRecord, b: &GameRecord| a.game.series_id == b.game.series_id;
    games
        .chunk_by(same)
        .map(|s| s.iter().filter(|g| g.game.valid).collect())
        .filter(|s: &Vec<_>| !s.is_empty())
        .collect()
}

fn side_of(g: &GameRecord, team: &str) -> Option<Side> {
    let (_, _, side) = g.teams.iter().find(|(id, _, _)| id.0 == team)?;
    Some(*side)
}

fn wins(series: &[&GameRecord], team: &str) -> u32 {
    let won = |g: &&&GameRecord| g.winner.is_some() && g.winner == side_of(g, team);
    series.iter().filter(won).count() as u32
}

/// Every series that can be replayed.
pub fn replay_index(
    games: &[GameRecord],
    status: GamesStatus,
    champions: &Champions,
) -> ReplayIndex {
    let mut series: Vec<ReplayOption> = by_series(games)
        .into_iter()
        .filter_map(|s| {
            let first = s[0];
            let teams = first.teams.each_ref().map(|(id, name, _)| TeamRef {
                id: id.0.clone(),
                name: name.clone(),
            });
            play(&s, &teams[0], &teams[1], champions, &mut |_, _, _| {}).ok()?;
            Some(ReplayOption {
                id: first.game.series_id.0.clone(),
                event: first.event.clone(),
                date: first.date.clone(),
                wins: teams.each_ref().map(|t| wins(&s, &t.id)),
                teams,
            })
        })
        .collect();
    series.reverse();
    let teams = scout::teams(games);
    let latest = |t: &TeamRef| t.name.starts_with(HOME_TEAM);
    let home = series.iter().flat_map(|s| &s.teams).find(|t| latest(t));
    let team = home
        .map(|t| t.id.clone())
        .or_else(|| teams.first().map(|t| t.id.clone()));
    ReplayIndex {
        status,
        teams,
        series,
        team,
    }
}

/// What really happened on a turn.
enum Event<'a> {
    Chose(&'a DraftAction),
    /// The ban isn't in the data: the team ran out of time, or lost it to a penalty.
    LostBan,
    /// The draft is complete.
    End,
}

/// Plays the drafts of a series through the app's own rules. `on_turn` sees the draft just
/// before each event.
fn play(
    series: &[&GameRecord],
    us: &TeamRef,
    them: &TeamRef,
    champions: &Champions,
    on_turn: &mut dyn FnMut(&Sandbox, &GameRecord, Event<'_>),
) -> Result<(), String> {
    let most = wins(series, &us.id).max(wins(series, &them.id));
    let mut draft = Sandbox::new(Side::Blue);
    draft.us = Some(us.clone());
    draft.opponent = Some(them.clone());
    draft.start_series(match most {
        1 => 1,
        2 => 3,
        _ => 5,
    })?;
    for (i, g) in series.iter().enumerate() {
        let ours = side_of(g, &us.id).ok_or("a game of other teams")?;
        side_of(g, &them.id).ok_or("a game of other teams")?;
        let actions = &g.draft.actions;
        let first_pick = actions.iter().find(|a| a.kind == ActionKind::Pick);
        let first = first_pick.ok_or("a game without a draft")?.side;
        draft.arrange(ours, first == ours)?;
        for a in actions {
            while let Some(turn) = draft.state.next_turn() {
                if (turn.side, turn.kind) == (a.side, a.kind) {
                    break;
                }
                on_turn(&draft, g, Event::LostBan);
                draft.skip_ban()?;
            }
            on_turn(&draft, g, Event::Chose(a));
            draft.apply(champions, &a.champion.0)?;
        }
        on_turn(&draft, g, Event::End);
        if i + 1 < series.len() {
            draft.next_game(g.winner.map(|w| w == ours))?;
        }
    }
    Ok(())
}

/// Replays `series` as `team` would have seen it, with only the games before it.
pub fn replay(
    games: &[GameRecord],
    models: &Models,
    champions: &Champions,
    series: &str,
    team: &str,
) -> Result<Replay, String> {
    let id = SeriesId(series.into());
    let start = games.iter().position(|g| g.game.series_id == id);
    let (before, rest) = games.split_at(start.ok_or("no such series")?);
    let played = by_series(rest);
    let played = played.first().ok_or("a series without games")?;
    if played[0].game.series_id != id {
        return Err("a series without a finished game".into());
    }
    let (ours, theirs): (Vec<_>, Vec<_>) = played[0]
        .teams
        .iter()
        .map(|(id, name, _)| TeamRef {
            id: id.0.clone(),
            name: name.clone(),
        })
        .partition(|t| t.id == team);
    let (Some(us), Some(them)) = (ours.first(), theirs.first()) else {
        return Err("this team didn't play that series".into());
    };

    let then = Then {
        models: Models {
            draft: DraftModel::train(before, champions).with_weights(models.draft.weights),
            draft_trained: models.draft_trained,
        },
        us: find_team(before, &us.id),
        them: find_team(before, &them.id),
        champions,
    };
    let mut out: Vec<ReplayGame> = Vec::new();
    play(played, us, them, champions, &mut |draft, g, event| {
        if draft.state.actions.is_empty() {
            out.push(ReplayGame {
                number: g.game.game_number,
                won: g.winner.map(|w| w == draft.state.our_side),
                turns: Vec::new(),
                bans: TopFive::default(),
                picks: TopFive::default(),
                picks_in_role: TopFive::default(),
                // No turn sees this: the draft is shown as it was before the game.
                story: game_story(
                    g,
                    then.models
                        .draft_trained
                        .then_some(&then.models.draft.weights),
                    champions,
                ),
            });
        }
        if let Some(game) = out.last_mut() {
            game.add(then.turn(draft, g, event));
        }
    })?;
    Ok(Replay {
        event: played[0].event.clone(),
        date: played[0].date.clone(),
        wins: [us, them].map(|t| wins(played, &t.id)),
        us: us.clone(),
        them: them.clone(),
        known_games: then.models.draft.games(),
        bans: TopFive::sum(out.iter().map(|g| g.bans)),
        picks: TopFive::sum(out.iter().map(|g| g.picks)),
        picks_in_role: TopFive::sum(out.iter().map(|g| g.picks_in_role)),
        games: out,
    })
}

impl ReplayGame {
    fn add(&mut self, turn: ReplayTurn) {
        if let Some(c) = turn.choice.as_ref().filter(|c| c.champion.is_some()) {
            if turn.view.turn.as_ref().map(|t| t.kind) == Some(ActionKind::Ban) {
                self.bans.add(c.place);
            } else {
                self.picks.add(c.place);
                if c.role.is_some() {
                    self.picks_in_role.add(c.place_in_role);
                }
            }
        }
        self.turns.push(turn);
    }
}

/// What the app knew when the series was played.
struct Then<'a> {
    models: Models,
    us: Option<KnownTeam>,
    them: Option<KnownTeam>,
    champions: &'a Champions,
}

impl Then<'_> {
    fn known(&self) -> Known<'_> {
        Known {
            us: self.us.as_ref(),
            them: self.them.as_ref(),
        }
    }

    fn turn(&self, draft: &Sandbox, g: &GameRecord, event: Event<'_>) -> ReplayTurn {
        let status = GamesStatus {
            state: GamesState::Ready,
            games: self.models.draft.games(),
            message: None,
        };
        let us = draft.us.as_ref();
        let known = self.known();
        let mut view = draft.view_knowing(&self.models, us, known, &status, self.champions, None);
        // Not shown here, and half the size of a replay.
        for team in [&mut view.us, &mut view.opponent].into_iter().flatten() {
            team.players.iter_mut().for_each(|p| p.next.clear());
        }
        let choice = draft.state.next_turn().and_then(|turn| match event {
            Event::Chose(a) => Some(self.choice(draft, g, turn, a)),
            Event::LostBan => Some(ReplayChoice {
                ours: turn.side == draft.state.our_side,
                champion: None,
                name: NO_BAN_NAME.into(),
                place: None,
                role: None,
                place_in_role: None,
            }),
            Event::End => None,
        });
        ReplayTurn { view, choice }
    }

    fn choice(&self, draft: &Sandbox, g: &GameRecord, turn: Turn, a: &DraftAction) -> ReplayChoice {
        let model = &self.models.draft;
        let teams = self.known().teams(draft.state.our_side);
        // As the Draft screen does: the draft seen by whoever moves.
        let mut s = draft.state.clone();
        s.our_side = turn.side;
        let place = |odds: Vec<(&ChampionId, f32)>| {
            let i = odds.iter().position(|(c, _)| **c == a.champion)?;
            u32::try_from(i + 1).ok()
        };
        let role = (turn.kind == ActionKind::Pick)
            .then(|| {
                let mut line_up = g.participants.iter();
                line_up
                    .find(|p| p.side == a.side && p.champion == a.champion)?
                    .role
            })
            .flatten();
        ReplayChoice {
            ours: turn.side == draft.state.our_side,
            champion: Some(a.champion.0.clone()),
            name: name_of(self.champions, &a.champion),
            place: match turn.kind {
                ActionKind::Ban => place(model.ban_odds(&s, teams)),
                ActionKind::Pick => place(model.pick_odds(&s, teams, None)),
            },
            role,
            place_in_role: role.and_then(|r| place(model.pick_odds(&s, teams, Some(r)))),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::{course, drafted_game};
    use core_model::Side::{Blue, Red};

    const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
    const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
    const C: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
    const D: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    /// Ten earlier games of the same two teams, the series "s" they then played (C9 on
    /// blue, then on red), and a later game in which they did something else.
    fn games() -> Vec<GameRecord> {
        let mut out: Vec<GameRecord> = (0..10)
            .map(|n| {
                let id = format!("old{n}");
                drafted_game(
                    (&id, 1),
                    "2026-01-05",
                    ["C9", "TL"],
                    [A, B],
                    Blue,
                    Some(Blue),
                )
            })
            .collect();
        let teams = ["C9", "TL"];
        out.push(drafted_game(
            ("s", 1),
            "2026-01-10",
            teams,
            [A, B],
            Red,
            Some(Red),
        ));
        let teams = ["TL", "C9"];
        out.push(drafted_game(
            ("s", 2),
            "2026-01-10",
            teams,
            [D, C],
            Blue,
            Some(Blue),
        ));
        out.push(drafted_game(
            ("new", 1),
            "2026-01-20",
            ["C9", "TL"],
            [C, D],
            Blue,
            None,
        ));
        out
    }

    fn models(games: &[GameRecord]) -> Models {
        Models::trained(DraftModel::train(games, &champs()))
    }

    fn replayed(series: &str) -> Replay {
        let games = games();
        replay(&games, &models(&games), &champs(), series, "C9").unwrap()
    }

    #[test]
    fn shows_the_draft_before_every_turn_and_what_was_chosen() {
        let r = replayed("s");
        assert_eq!((r.us.id.as_str(), r.them.id.as_str()), ("C9", "TL"));
        assert_eq!(
            (r.wins, r.event.as_str(), r.date.as_str()),
            ([0, 2], "LCS", "2026-01-10")
        );
        let first = &r.games[0];
        assert_eq!((first.number, first.won), (1, Some(false)));
        assert_eq!(first.turns.len(), 21, "20 turns and the finished draft");
        // Red drafted first, and we were blue.
        let turn = &first.turns[0];
        assert_eq!(turn.view.turn.as_ref().unwrap().text, "Red ban 1 of 5");
        assert!(turn.view.red.bans[0].champion.is_none());
        let choice = turn.choice.as_ref().unwrap();
        assert_eq!((choice.ours, choice.name.as_str()), (false, "Yone"));
        assert_eq!(
            first.turns[1].view.red.bans[0].champion.as_deref(),
            Some("Yone")
        );
        let end = &first.turns[20];
        assert!(end.choice.is_none() && end.view.complete);
        // Game 2 is played on the other side, with game 1's champions locked.
        let second = &r.games[1].turns[0].view;
        assert_eq!((second.our_side, second.we_draft_first), (Red, false));
        assert_eq!(second.series.as_ref().unwrap().locked.len(), 10);
        assert_eq!(second.opponent.as_ref().unwrap().players[0].name, "TL Top");
    }

    #[test]
    fn says_where_the_choice_was_in_our_list() {
        let r = replayed("s");
        // Their first pick, Gnar, is what they always play.
        let choice = r.games[0].turns[6].choice.as_ref().unwrap();
        assert_eq!(
            (choice.name.as_str(), choice.role),
            ("Gnar", Some(Role::Top))
        );
        assert!(choice.place.unwrap() <= 5);
        assert_eq!(choice.place_in_role, Some(1));
        // A list of the turn's suggestions agrees with that place.
        let listed = &r.games[0].turns[6].view.suggestions;
        let place = listed.iter().position(|s| s.name == "Gnar").unwrap() + 1;
        assert_eq!(choice.place, Some(place as u32));
        // Bans have no role.
        let ban = r.games[0].turns[0].choice.as_ref().unwrap();
        assert!(ban.role.is_none() && ban.place_in_role.is_none() && ban.place.is_some());
    }

    #[test]
    fn knows_only_what_was_played_before_that_day() {
        let r = replayed("s");
        assert_eq!(r.known_games, 10);
        // Nobody had played C and D yet: a hit in game 2 is luck.
        assert!(r.games[1].picks.hits < r.games[0].picks.hits / 2);
        let opponent = r.games[1].turns[0].view.opponent.as_ref().unwrap();
        assert_eq!(
            (opponent.games, opponent.latest.as_deref()),
            (10, Some("2026-01-05"))
        );
        let games = games();
        let first = replay(&games, &models(&games), &champs(), "old0", "TL").unwrap();
        assert_eq!(first.known_games, 0);
    }

    #[test]
    fn counts_how_often_the_choice_was_in_the_top_five() {
        let r = replayed("s");
        let game = &r.games[0];
        assert_eq!(
            (game.picks.total, game.bans.total, game.picks_in_role.total),
            (10, 10, 10)
        );
        let hits = |kind: ActionKind| {
            let real = game.turns.iter().filter(|t| {
                let hit = t
                    .choice
                    .as_ref()
                    .is_some_and(|c| c.place.is_some_and(|p| p <= 5));
                hit && t.view.turn.as_ref().unwrap().kind == kind
            });
            real.count() as u32
        };
        assert_eq!(game.picks.hits, hits(ActionKind::Pick));
        assert_eq!(game.bans.hits, hits(ActionKind::Ban));
        assert_eq!(
            game.picks_in_role.hits, 10,
            "both teams play what they always play"
        );
        assert_eq!(r.picks.total, 20);
        assert_eq!(r.picks.hits, game.picks.hits + r.games[1].picks.hits);
    }

    #[test]
    fn a_lost_ban_is_a_turn_without_a_choice() {
        let mut games = games();
        // Blue's second ban (the fourth action: red drafted first) isn't in the data.
        games[10].draft.actions.remove(3);
        let r = replay(&games, &models(&games), &champs(), "s", "C9").unwrap();
        let game = &r.games[0];
        assert_eq!((game.turns.len(), game.bans.total), (21, 9));
        let lost = game.turns[3].choice.as_ref().unwrap();
        assert_eq!((lost.name.as_str(), lost.place), ("No ban", None));
        assert_eq!(
            game.turns[4].view.blue.bans[1].name.as_deref(),
            Some("No ban")
        );
    }

    #[test]
    fn what_cannot_be_replayed_is_an_error_and_not_offered() {
        let mut games = games();
        games[10].draft.actions.swap(8, 9);
        assert!(replay(&games, &models(&games), &champs(), "s", "C9").is_err());
        let ids = |games: &[GameRecord]| -> Vec<String> {
            let index = replay_index(games, ready(), &champs());
            index.series.into_iter().map(|s| s.id).collect()
        };
        assert!(!ids(&games).contains(&"s".to_string()));
        for (series, team) in [("nope", "C9"), ("old1", "T1")] {
            assert!(replay(&games, &models(&games), &champs(), series, team).is_err());
        }
        games[12].game.valid = false;
        assert!(
            !ids(&games).contains(&"new".to_string()),
            "no finished game"
        );
    }

    #[test]
    fn the_course_of_a_game_changes_no_turn() {
        let mut with = games();
        // Each game but the series' second one gets a course, the earlier ones too.
        for (i, g) in with.iter_mut().enumerate() {
            if i != 11 {
                g.course = course(1800, |t| t as i32);
            }
        }
        let replayed =
            |games: &[GameRecord]| replay(games, &models(games), &champs(), "s", "C9").unwrap();
        let mut told = replayed(&with);
        let stories: Vec<_> = told.games.iter_mut().map(|g| g.story.take()).collect();
        assert_eq!(told, replayed(&games()));
        let weights = models(&with).draft.weights;
        assert_eq!(stories[0], game_story(&with[10], Some(&weights), &champs()));
        assert!(stories[0].is_some() && stories[1].is_none(), "{stories:?}");
    }

    #[test]
    fn without_a_trained_model_a_story_says_only_what_the_data_shows() {
        let mut games = games();
        games[10].course = course(1800, |t| t as i32);
        let models = Models::untrained(&champs());
        let r = replay(&games, &models, &champs(), "s", "C9").unwrap();
        let story = r.games[0].story.as_ref().unwrap();
        assert_eq!(
            (story.length, story.lead.len(), story.at_15),
            (1800, 181, Some(900))
        );
        assert_eq!(
            (&story.loser, &story.swings, story.biggest),
            (&None, &None, None)
        );
    }

    fn ready() -> GamesStatus {
        GamesStatus {
            state: crate::scout::GamesState::Ready,
            games: 13,
            message: None,
        }
    }

    #[test]
    fn the_index_lists_the_latest_series_first_and_opens_on_the_home_team() {
        let mut games = games();
        for team in games.iter_mut().flat_map(|g| &mut g.teams) {
            if team.0 .0 == "C9" {
                team.1 = "Cloud9 Kia".into();
            }
        }
        let index = replay_index(&games, ready(), &champs());
        assert_eq!(index.team.as_deref(), Some("C9"));
        assert_eq!(index.series.len(), 12);
        let [new, s, ..] = index.series.as_slice() else {
            panic!("no series");
        };
        assert_eq!((new.id.as_str(), new.wins), ("new", [0, 0]));
        let names = s.teams.each_ref().map(|t| t.name.as_str());
        assert_eq!((names, s.wins), (["Cloud9 Kia", "Team TL"], [0, 2]));
        assert_eq!(replay_index(&[], ready(), &champs()).team, None);
    }
}

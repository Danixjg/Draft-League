//! The form a drafted scrim is saved with (specs/14-scrims.md, "Draft"): filled in with
//! what the app knows, corrected by the coach, and turned into the games that are kept.

use crate::draft_view::name_of;
use crate::sandbox::Sandbox;
use crate::scout;
use crate::team_view::{find_team, KnownTeam};
use champions::Champions;
use core_model::{day, ActionKind, ChampionId, GameRecord, Role, Side};
use draft_engine::{is_skipped_ban, DraftModel, SeriesGame, ROLES};
use scrims::{format_of, DecidedBy, Entry, Played, Scrim, ScrimError, Taken};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What we are called when neither the coach nor the match data says.
const OUR_TEAM: &str = "Our team";

/// What the coach fills in and saves.
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ScrimForm {
    pub them: String,
    /// `YYYY-MM-DD`; empty until the interface fills in the coach's own day.
    pub date: String,
    pub patch: String,
    /// Who enters the games.
    pub by: String,
    /// The games that aren't saved, in order.
    pub games: Vec<GameForm>,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct GameForm {
    pub game: u8,
    pub side: Side,
    pub we_won: Option<bool>,
    pub decided_by: Option<DecidedBy>,
    pub ours: Vec<PickForm>,
    pub theirs: Vec<PickForm>,
    pub note: String,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct PickForm {
    pub role: Role,
    pub champion: String,
    /// The champion's name, for showing only.
    pub name: String,
    /// Asked for our team only.
    pub player: String,
}

/// The form with what to choose from.
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ScrimFormView {
    pub form: ScrimForm,
    pub us: String,
    pub players: Vec<String>,
    pub opponents: Vec<String>,
}

/// What the form is filled in from, besides the draft.
pub struct Around<'a> {
    pub games: &'a [GameRecord],
    pub model: &'a DraftModel,
    pub champions: &'a Champions,
    pub scrims: &'a [Scrim],
    pub by: &'a str,
}

/// Our team's name, else "Our team".
pub fn our_name(s: &Sandbox, games: &[GameRecord]) -> String {
    s.our_team(games)
        .map_or_else(|| OUR_TEAM.into(), |t| t.name)
}

/// The form for the games of the series that aren't saved. A game that was saved before
/// opens with what was entered then, so that saving it again loses nothing.
pub fn new_form(s: &Sandbox, around: &Around<'_>) -> Result<ScrimFormView, String> {
    let unsaved = s.unsaved();
    if unsaved.is_empty() {
        return Err("There is no finished game to save.".into());
    }
    let team = s.our_team(around.games);
    let us = our_name(s, around.games);
    let known = team.as_ref().and_then(|t| find_team(around.games, &t.id));
    let five = our_five(around, &us, known.as_ref());
    let block = s.saved.as_ref().map(|b| b.id.as_str());
    let saved: Vec<&Scrim> = newest_first(around.scrims)
        .into_iter()
        .filter(|scrim| Some(scrim.block.as_str()) == block)
        .collect();
    let earlier = |number: u8| {
        let id = scrims::id(block?, number);
        saved.iter().copied().find(|scrim| scrim.id == id)
    };
    let games = s.series.iter().flat_map(|series| series.games());
    let games = games
        .zip(1u8..)
        .filter(|(_, number)| unsaved.contains(number))
        .map(|(game, number)| game_form(game, number, around, &five, earlier(number)))
        .collect();
    // The day is known only if every game of the form was saved before.
    let again = unsaved.iter().all(|n| earlier(*n).is_some());
    let first = unsaved.first().and_then(|n| earlier(*n));
    let date = first.filter(|_| again).map(|scrim| scrim.date.clone());
    // What holds for the whole block comes from its newest saved game.
    let latest = saved.first();
    let them = latest.map(|scrim| scrim.them.clone());
    let them = them.or_else(|| s.opponent.as_ref().map(|t| t.name.clone()));
    let patch = latest.map(|scrim| scrim.patch.clone().unwrap_or_default());
    Ok(ScrimFormView {
        form: ScrimForm {
            them: them.unwrap_or_default(),
            date: date.unwrap_or_default(),
            patch: patch.unwrap_or_else(|| last_patch(around)),
            by: around.by.to_string(),
            games,
        },
        players: player_names(around, known.as_ref()),
        opponents: opponent_names(around, team.as_ref().map(|t| t.id.as_str()), &us),
        us,
    })
}

pub(crate) fn newest_first<'a>(scrims: impl IntoIterator<Item = &'a Scrim>) -> Vec<&'a Scrim> {
    let mut sorted: Vec<&Scrim> = scrims.into_iter().collect();
    sorted.sort_by(|a, b| b.age().cmp(&a.age()));
    sorted
}

/// What `scrim` has for our five picks (`ours`), or for theirs.
fn team_of(scrim: &Scrim, ours: bool) -> impl Iterator<Item = &Played> {
    let side = if ours {
        scrim.our_side
    } else {
        scrim.our_side.opponent()
    };
    scrim.picks.iter().filter(move |p| p.side == side)
}

/// Who played each role for us in `scrim`.
fn players_of(scrim: &Scrim) -> Vec<(Role, String)> {
    team_of(scrim, true)
        .filter_map(|p| Some((p.role, p.player.clone()?)))
        .collect()
}

/// Who is expected in each role: the five of our newest scrim, unless an official game
/// came after it; else the five of that game.
fn our_five(around: &Around<'_>, us: &str, known: Option<&KnownTeam>) -> Vec<(Role, String)> {
    let official = known.and_then(|k| day(&k.latest));
    let newest = around
        .scrims
        .iter()
        .filter(|s| s.us == us)
        .max_by_key(|s| s.age());
    if let Some(scrim) = newest.filter(|s| day(&s.date) >= official) {
        return players_of(scrim);
    }
    let lineup = known.map_or(&[][..], |k| k.profile.lineup());
    lineup
        .iter()
        .filter_map(|p| Some((p.role?, p.name.clone())))
        .collect()
}

/// The patch of the newest scrim that has one, else that of the champion list.
fn last_patch(around: &Around<'_>) -> String {
    let entered = around
        .scrims
        .iter()
        .filter(|s| s.patch.is_some())
        .max_by_key(|s| s.age())
        .and_then(|s| s.patch.clone());
    entered.unwrap_or_else(|| {
        // `16.23.1` is patch 16.23.
        let parts: Vec<&str> = around.champions.version().split('.').take(2).collect();
        parts.join(".")
    })
}

/// The finished game `number`. `earlier` is how it was saved before: a team that still
/// has the same champions keeps its roles, else they are those the model expects.
fn game_form(
    game: &SeriesGame,
    number: u8,
    around: &Around<'_>,
    five: &[(Role, String)],
    earlier: Option<&Scrim>,
) -> GameForm {
    // We may have changed since, but not who played which role.
    let five = earlier.map_or_else(|| five.to_vec(), players_of);
    let rows = |ours: bool| -> Vec<PickForm> {
        let side = if ours {
            game.our_side
        } else {
            game.our_side.opponent()
        };
        let picks: Vec<&ChampionId> = game
            .actions
            .iter()
            .filter(|a| a.side == side && a.kind == ActionKind::Pick)
            .map(|a| &a.champion)
            .collect();
        let roles = earlier
            .and_then(|scrim| saved_roles(scrim, ours, &picks))
            .unwrap_or_else(|| around.model.assign_roles(&picks));
        let rows = picks.iter().zip(roles).map(|(champion, role)| {
            let player = five.iter().find(|(r, _)| ours && *r == role);
            let player = player.map(|(_, name)| name.as_str());
            pick_form(around.champions, champion, role, player)
        });
        by_role(rows)
    };
    GameForm {
        game: number,
        side: game.our_side,
        we_won: game.we_won,
        decided_by: earlier.and_then(|scrim| scrim.decided_by),
        ours: rows(true),
        theirs: rows(false),
        note: earlier.map_or_else(String::new, |scrim| scrim.note.clone()),
    }
}

/// The roles `scrim` has for `picks`, if the team had just these champions then.
fn saved_roles(scrim: &Scrim, ours: bool, picks: &[&ChampionId]) -> Option<Vec<Role>> {
    if team_of(scrim, ours).count() != picks.len() {
        return None;
    }
    let role = |c: &&ChampionId| team_of(scrim, ours).find(|p| p.champion == **c);
    picks.iter().map(|c| role(c).map(|p| p.role)).collect()
}

fn pick_form(
    champions: &Champions,
    champion: &ChampionId,
    role: Role,
    player: Option<&str>,
) -> PickForm {
    PickForm {
        role,
        champion: champion.0.clone(),
        name: name_of(champions, champion),
        player: player.unwrap_or_default().to_string(),
    }
}

/// From Top to Support.
fn by_role(rows: impl Iterator<Item = PickForm>) -> Vec<PickForm> {
    let mut rows: Vec<PickForm> = rows.collect();
    rows.sort_by_key(|p| role_place(p.role));
    rows
}

/// Our five picks of a saved game (`ours`), or theirs, as the form has them.
pub(crate) fn saved_picks(scrim: &Scrim, ours: bool, champions: &Champions) -> Vec<PickForm> {
    let rows = team_of(scrim, ours)
        .map(|p| pick_form(champions, &p.champion, p.role, p.player.as_deref()));
    by_role(rows)
}

/// A saved game as a form, to correct it with. Who corrects it is left to the app. The
/// names to choose from are those of `scrim` and `others`.
pub(crate) fn saved_form(scrim: &Scrim, others: &[Scrim], champions: &Champions) -> ScrimFormView {
    let all = newest_first(others.iter().chain([scrim]));
    ScrimFormView {
        form: ScrimForm {
            them: scrim.them.clone(),
            date: scrim.date.clone(),
            patch: scrim.patch.clone().unwrap_or_default(),
            by: String::new(),
            games: vec![GameForm {
                game: scrim.game,
                side: scrim.our_side,
                we_won: scrim.we_won,
                decided_by: scrim.decided_by,
                ours: saved_picks(scrim, true, champions),
                theirs: saved_picks(scrim, false, champions),
                note: scrim.note.clone(),
            }],
        },
        us: scrim.us.clone(),
        players: once(players_in(&all)),
        opponents: once(opponents_in(&all)),
    }
}

/// Who played in `scrims`, in their order, as often as they did.
fn players_in<'a>(scrims: &'a [&'a Scrim]) -> impl Iterator<Item = &'a str> {
    let picks = scrims.iter().flat_map(|s| &s.picks);
    picks.filter_map(|p| p.player.as_deref())
}

/// Who `scrims` were against, in their order.
fn opponents_in<'a>(scrims: &'a [&'a Scrim]) -> impl Iterator<Item = &'a str> {
    scrims.iter().map(|s| s.them.as_str())
}

/// Where `role` stands in [`ROLES`].
fn role_place(role: Role) -> usize {
    ROLES.iter().position(|r| *r == role).unwrap_or(ROLES.len())
}

/// Each name once, where it first comes.
fn once<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    names
        .filter(|n| !n.is_empty() && seen.insert(*n))
        .map(str::to_string)
        .collect()
}

/// The likeliest players first: those of the scrims, then our line-up, then everyone.
fn player_names(around: &Around<'_>, known: Option<&KnownTeam>) -> Vec<String> {
    let scrims = newest_first(around.scrims);
    let lineup = known.map_or(&[][..], |k| k.profile.lineup());
    let lineup = lineup.iter().map(|p| p.name.as_str());
    let all = around.games.iter().flat_map(|g| &g.participants);
    once(
        players_in(&scrims)
            .chain(lineup)
            .chain(all.map(|p| p.name.as_str())),
    )
}

/// Teams we scrimmed, then the other teams of the match data.
fn opponent_names(around: &Around<'_>, our_id: Option<&str>, us: &str) -> Vec<String> {
    let teams = scout::teams(around.games);
    let others = teams
        .iter()
        .filter(|t| our_id != Some(t.id.as_str()) && t.name != us)
        .map(|t| t.name.as_str());
    let scrimmed = newest_first(around.scrims);
    once(opponents_in(&scrimmed).chain(others))
}

/// The filled-in form as the games to keep, one for each game of `s` that isn't saved.
/// `scrims` are the saved ones: a game saved before keeps its log.
pub fn games_from(
    s: &Sandbox,
    us: &str,
    form: &ScrimForm,
    block: &str,
    now: &str,
    scrims: &[Scrim],
) -> Result<Vec<Scrim>, String> {
    let asked = form.games.iter().map(|g| g.game);
    if !asked.eq(s.unsaved()) {
        return Err("The series has changed. Open the form again.".into());
    }
    let finished = s.series.iter().flat_map(|series| series.games());
    let by_number = finished.zip(1u8..);
    // The form's games are some of the finished ones, in order: each is found by number.
    by_number
        .filter_map(|(game, number)| {
            let filled = form.games.iter().find(|g| g.game == number)?;
            Some((game, filled))
        })
        .map(|(game, filled)| {
            let scrim = filled_in(drafted(game, filled.game, us, block), filled, form);
            let old = scrims.iter().find(|o| o.id == scrim.id);
            logged(scrim, old, &form.by, now).map_err(|e| format!("Game {}: {e}", filled.game))
        })
        .collect()
}

/// A saved game as the corrected form has it. A wrong draft isn't corrected here: undo
/// it on the Draft screen, or delete the game.
pub fn changed(scrim: &Scrim, form: &ScrimForm, now: &str) -> Result<Scrim, String> {
    let filled = match form.games.as_slice() {
        [filled] if filled.game == scrim.game => filled,
        _ => return Err("The game has changed. Open it again.".into()),
    };
    let new = filled_in(scrim.clone(), filled, form);
    logged(new, Some(scrim), &form.by, now).map_err(|e| e.to_string())
}

/// `scrim` with the log of `old`, how it is saved now, and an entry for what differs
/// from it; checked.
fn logged(mut scrim: Scrim, old: Option<&Scrim>, by: &str, now: &str) -> Result<Scrim, ScrimError> {
    scrim.log = old.map_or_else(Vec::new, |o| o.log.clone());
    // Saving the same again is no change, so that a second try adds no entry.
    if old != Some(&scrim) {
        scrim.log.push(Entry {
            by: by.trim().to_string(),
            at: now.to_string(),
        });
    }
    scrim.check()?;
    Ok(scrim)
}

/// What the draft says about one game. The rest is still to be filled in.
fn drafted(game: &SeriesGame, number: u8, us: &str, block: &str) -> Scrim {
    let draft = game
        .actions
        .iter()
        .map(|a| Taken {
            side: a.side,
            kind: a.kind,
            champion: (!is_skipped_ban(a)).then(|| a.champion.clone()),
        })
        .collect();
    Scrim {
        format: format_of(None),
        id: scrims::id(block, number),
        block: block.to_string(),
        game: number,
        date: String::new(),
        patch: None,
        us: us.trim().to_string(),
        them: String::new(),
        our_side: game.our_side,
        draft,
        picks: Vec::new(),
        we_won: None,
        decided_by: None,
        note: String::new(),
        log: Vec::new(),
    }
}

/// `scrim` with what the form says. Its side and draft stay as they are.
fn filled_in(scrim: Scrim, filled: &GameForm, form: &ScrimForm) -> Scrim {
    let played = |side: Side, p: &PickForm, player: Option<String>| Played {
        side,
        role: p.role,
        champion: ChampionId(p.champion.clone()),
        player,
    };
    let ours = scrim.our_side;
    let mut picks: Vec<Played> = filled
        .ours
        .iter()
        .map(|p| played(ours, p, Some(p.player.trim().to_string())))
        .chain(
            filled
                .theirs
                .iter()
                .map(|p| played(ours.opponent(), p, None)),
        )
        .collect();
    // In one order, however the form lists them, so that equal games compare equal.
    picks.sort_by_key(|p| (p.side != ours, role_place(p.role)));
    let patch = form.patch.trim();
    Scrim {
        date: form.date.clone(),
        patch: (!patch.is_empty()).then(|| patch.to_string()),
        them: form.them.trim().to_string(),
        picks,
        we_won: filled.we_won,
        // The file's format follows the choice, also when it is taken back.
        format: format_of(filled.decided_by),
        decided_by: filled.decided_by,
        note: filled.note.trim().to_string(),
        ..scrim
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::sandbox::tests::finish_draft;
    use crate::team_view::TeamRef;
    use core_model::{PlayerId, TeamId};

    const OURS: [&str; 5] = ["Gnar", "Vi", "Azir", "Ashe", "Neeko"];
    const THEIRS: [&str; 5] = ["Rumble", "Sejuani", "Ahri", "Jinx", "Rakan"];
    const NOW: &str = "2026-12-29T18:42:00.000Z";

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    /// One official game of C9 against TL, with the picks of the scrim.
    fn official() -> Vec<GameRecord> {
        vec![crate::testing::drafted_game(
            ("s1", 1),
            "2026-12-01",
            ["C9", "TL"],
            [OURS, THEIRS],
            Side::Blue,
            None,
        )]
    }

    fn team(id: &str, name: &str) -> TeamRef {
        TeamRef {
            id: id.into(),
            name: name.into(),
        }
    }

    /// The whole draft of the scrim, each team picking from Support to Top.
    fn draft_game(s: &mut Sandbox, c: &Champions) {
        const BANS: [&str; 10] = [
            "Zed", "Yone", "Zyra", "Yorick", "Zoe", "Yuumi", "Zac", "Zeri", "Yasuo", "Ziggs",
        ];
        let mut bans = BANS.into_iter();
        while let Some(turn) = s.state.next_turn() {
            let next = match turn.kind {
                ActionKind::Ban => bans.next().unwrap(),
                ActionKind::Pick => {
                    let picks = if turn.side == Side::Blue {
                        OURS
                    } else {
                        THEIRS
                    };
                    picks[4 - s.state.count(turn.side, turn.kind)]
                }
            };
            s.apply(c, next).unwrap();
        }
    }

    /// A scrim of C9 against TL whose game 1 is drafted and won.
    fn played() -> Sandbox {
        let mut s = Sandbox::new(Side::Blue);
        s.us = Some(team("C9", "Team C9"));
        s.opponent = Some(team("TL", "Team TL"));
        s.start_scrim(3).unwrap();
        draft_game(&mut s, &champs());
        s.next_game(Some(true)).unwrap();
        s
    }

    /// The form for `s`, with the match data `games` and a model trained on it.
    fn form_for(
        s: &Sandbox,
        games: &[GameRecord],
        scrims: &[Scrim],
    ) -> Result<ScrimFormView, String> {
        let champions = champs();
        let model = DraftModel::train(games, &champions);
        let around = Around {
            games,
            model: &model,
            champions: &champions,
            scrims,
            by: "Coach A",
        };
        new_form(s, &around)
    }

    fn form(scrims: &[Scrim]) -> ScrimFormView {
        form_for(&played(), &official(), scrims).unwrap()
    }

    /// The filled-in form with the coach's day added, as the interface does.
    fn dated(date: &str) -> ScrimForm {
        let mut form = form(&[]).form;
        form.date = date.into();
        form
    }

    fn save(form: &ScrimForm, scrims: &[Scrim]) -> Result<Vec<Scrim>, String> {
        games_from(&played(), "Team C9", form, "b1", NOW, scrims)
    }

    /// A saved scrim of `date` and `patch` in which `mid` played Mid.
    fn scrim_of(date: &str, mid: &str, patch: &str) -> Scrim {
        let mut form = dated(date);
        form.patch = patch.into();
        form.games[0].ours[2].player = mid.into();
        save(&form, &[]).unwrap().remove(0)
    }

    fn players(game: &GameForm) -> Vec<&str> {
        game.ours.iter().map(|p| p.player.as_str()).collect()
    }

    #[test]
    fn the_form_is_filled_in_with_what_the_app_knows() {
        let v = form(&[]);
        let g = &v.form.games[0];
        assert_eq!(
            (v.us.as_str(), v.form.them.as_str()),
            ("Team C9", "Team TL")
        );
        assert_eq!((v.form.patch.as_str(), v.form.date.as_str()), ("16.23", ""));
        assert_eq!(v.form.by, "Coach A");
        assert_eq!((g.game, g.side, g.we_won), (1, Side::Blue, Some(true)));
        let ours: Vec<_> = g
            .ours
            .iter()
            .map(|p| (p.role, p.champion.as_str(), p.player.as_str()))
            .collect();
        assert_eq!(ours[2], (Role::Mid, "Azir", "C9 Mid"));
        assert_eq!(g.ours.iter().map(|p| p.role).collect::<Vec<_>>(), ROLES);
        assert_eq!(g.theirs[0].champion, "Rumble");
        assert!(g.theirs.iter().all(|p| p.player.is_empty()));
        assert_eq!(v.opponents, ["Team TL"]);
        assert_eq!(v.players[..3], ["C9 Top", "C9 Jungle", "C9 Mid"]);
        assert_eq!(v.players.len(), 10, "each once, theirs too");
    }

    #[test]
    fn the_five_of_a_newer_scrim_come_first() {
        let newer = scrim_of("2026-12-20", "Player C", "16.24");
        let v = form(std::slice::from_ref(&newer));
        assert_eq!(players(&v.form.games[0])[2], "Player C");
        assert_eq!(v.form.patch, "16.24");
        assert_eq!(v.players[2], "Player C", "names from scrims lead");

        let older = scrim_of("2026-11-20", "Player C", "16.22");
        let v = form(std::slice::from_ref(&older));
        assert_eq!(players(&v.form.games[0])[2], "C9 Mid");
        assert_eq!(v.form.patch, "16.22", "still the last patch entered");

        // Of two scrims the later day counts, whatever their order.
        let v = form(&[newer, older]);
        assert_eq!(players(&v.form.games[0])[2], "Player C");
    }

    /// The ids of blocks are random: on one day the time of entry counts.
    #[test]
    fn of_two_blocks_on_one_day_the_later_entered_counts() {
        let block = |id: &str, hour: &str, mid: &str, patch: &str| {
            let mut s = scrim_of("2026-12-20", mid, patch);
            s.block = id.into();
            s.id = scrims::id(id, 1);
            s.log[0].at = format!("2026-12-20T{hour}:00:00.000Z");
            s
        };
        let morning = block("b", "10", "Player Early", "16.23");
        let evening = block("a", "18", "Player Late", "16.24");
        let v = form(&[morning, evening]);
        assert_eq!(players(&v.form.games[0])[2], "Player Late");
        assert_eq!(v.form.patch, "16.24");
    }

    #[test]
    fn a_skipped_ban_is_saved_without_a_champion() {
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        s.skip_ban().unwrap();
        draft_game(&mut s, &champs());
        s.next_game(Some(true)).unwrap();
        let v = form_for(&s, &[], &[]).unwrap();
        let mut form = v.form;
        form.them = "Team TL".into();
        form.date = "2026-12-29".into();
        for pick in &mut form.games[0].ours {
            pick.player = format!("Player {:?}", pick.role);
        }
        let saved = games_from(&s, &v.us, &form, "b1", NOW, &[])
            .unwrap()
            .remove(0);
        assert_eq!(saved.draft.len(), 20);
        assert_eq!(
            (saved.draft[0].kind, &saved.draft[0].champion),
            (ActionKind::Ban, &None)
        );
        assert!(saved.draft[1..].iter().all(|t| t.champion.is_some()));
        let text = scrims::to_text(&saved).unwrap();
        assert_eq!(scrims::from_text(&text).unwrap(), saved);
    }

    #[test]
    fn another_teams_scrim_gives_names_but_not_our_five() {
        let mut other = scrim_of("2026-12-20", "Player C", "16.24");
        other.us = "Academy".into();
        other.them = "T1 / Academy".into();
        let v = form(&[other]);
        assert_eq!(players(&v.form.games[0])[2], "C9 Mid");
        assert_eq!(v.form.patch, "16.24");
        assert!(v.players.contains(&"Player C".to_string()));
        assert_eq!(v.opponents, ["T1 / Academy", "Team TL"]);
    }

    #[test]
    fn without_match_data_the_names_are_typed() {
        let mut s = played();
        s.us = None;
        s.opponent = None;
        let v = form_for(&s, &[], &[]).unwrap();
        assert_eq!((v.us.as_str(), v.form.them.as_str()), ("Our team", ""));
        assert!(v.players.is_empty() && v.opponents.is_empty());
        let g = &v.form.games[0];
        for rows in [&g.ours, &g.theirs] {
            assert_eq!(rows.iter().map(|p| p.role).collect::<Vec<_>>(), ROLES);
        }
        assert!(players(g).iter().all(|p| p.is_empty()));
    }

    /// Game 1 of [`played`], saved as block `b1` after `edit` of its form.
    fn saved_once(edit: impl FnOnce(&mut ScrimForm)) -> (Sandbox, Vec<Scrim>) {
        let mut s = played();
        let mut form = dated("2026-12-29");
        edit(&mut form);
        let block = s.block(|| "b1".into());
        let saved = games_from(&s, "Team C9", &form, &block, NOW, &[]).unwrap();
        s.mark_saved();
        (s, saved)
    }

    /// What a coach typed and corrected: a note, both teams' top two swapped, a player
    /// and an opponent.
    fn corrected(form: &mut ScrimForm) {
        form.them = "T1 / Academy".into();
        let game = &mut form.games[0];
        game.note = "Early dragons.".into();
        game.ours[2].player = "Player C".into();
        for rows in [&mut game.ours, &mut game.theirs] {
            rows[0].role = Role::Jungle;
            rows[1].role = Role::Top;
        }
    }

    fn champions_of(rows: &[PickForm]) -> Vec<&str> {
        rows.iter().map(|p| p.champion.as_str()).collect()
    }

    #[test]
    fn a_game_saved_before_opens_with_what_was_entered() {
        let (mut s, saved) = saved_once(corrected);
        assert!(s.undo());
        s.next_game(Some(false)).unwrap();
        let v = form_for(&s, &official(), &saved).unwrap();
        assert_eq!(
            (v.form.them.as_str(), v.form.date.as_str()),
            ("T1 / Academy", "2026-12-29")
        );
        let g = &v.form.games[0];
        assert_eq!(g.we_won, Some(false), "the result just entered");
        assert_eq!(g.note, "Early dragons.");
        assert_eq!(champions_of(&g.ours)[..2], ["Vi", "Gnar"]);
        assert_eq!(champions_of(&g.theirs)[..2], ["Sejuani", "Rumble"]);
        assert_eq!(players(g)[2], "Player C");
    }

    #[test]
    fn a_game_saved_again_opens_with_what_decided_it() {
        let (mut s, saved) = saved_once(|form| form.games[0].decided_by = Some(DecidedBy::Fight));
        assert!(s.undo());
        s.next_game(Some(false)).unwrap();
        let v = form_for(&s, &official(), &saved).unwrap();
        assert_eq!(v.form.games[0].decided_by, Some(DecidedBy::Fight));
    }

    #[test]
    fn a_team_with_other_champions_gets_the_models_roles_and_the_same_players() {
        let (mut s, saved) = saved_once(corrected);
        // Game 1 again, with another champion for our last pick.
        for _ in 0..3 {
            assert!(s.undo());
        }
        for champion in ["Garen", THEIRS[0]] {
            s.apply(&champs(), champion).unwrap();
        }
        s.next_game(Some(true)).unwrap();
        let v = form_for(&s, &official(), &saved).unwrap();
        let g = &v.form.games[0];
        assert_eq!(champions_of(&g.ours)[..2], ["Garen", "Vi"]);
        assert_eq!(players(g)[2], "Player C");
        assert_eq!(champions_of(&g.theirs)[..2], ["Sejuani", "Rumble"]);
        assert_eq!(g.note, "Early dragons.");
    }

    #[test]
    fn the_next_game_of_a_saved_block_goes_on_from_it() {
        let (mut s, saved) = saved_once(|form| {
            corrected(form);
            form.patch = String::new();
        });
        finish_draft(&mut s, &champs());
        s.next_game(Some(true)).unwrap();
        let v = form_for(&s, &official(), &saved).unwrap();
        assert_eq!(v.form.games.iter().map(|g| g.game).collect::<Vec<_>>(), [2]);
        assert_eq!(v.form.date, "");
        assert_eq!(v.form.them, "T1 / Academy");
        assert_eq!(v.form.patch, "", "none was entered in this block");
        assert_eq!(v.form.games[0].note, "");

        let mut form = v.form;
        form.date = "2026-12-29".into();
        let block = s.block(|| "b2".into());
        let next = games_from(&s, &v.us, &form, &block, NOW, &saved).unwrap();
        let ids: Vec<_> = next.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["b1-2"]);
    }

    #[test]
    fn names_from_newer_scrims_come_first() {
        let mut older = scrim_of("2026-11-20", "Player Old", "16.22");
        older.them = "Old Team".into();
        let mut newer = scrim_of("2026-12-20", "Player New", "16.24");
        newer.them = "New Team".into();
        newer.block = "b2".into();
        let v = form(&[older, newer]);
        let place = |name: &str| v.players.iter().position(|p| p == name);
        assert!(place("Player New") < place("Player Old"), "{:?}", v.players);
        assert_eq!(v.opponents[..2], ["New Team", "Old Team"]);
    }

    #[test]
    fn there_is_no_form_without_a_finished_game() {
        let mut s = played();
        s.block(|| "b1".into());
        s.mark_saved();
        assert_eq!(
            form_for(&s, &official(), &[]),
            Err("There is no finished game to save.".into())
        );
    }

    #[test]
    fn a_filled_in_form_becomes_a_game() {
        // Ids that differ from every name.
        let mut games = official();
        games[0].teams[0].0 = TeamId("team-4711".into());
        games[0].teams[1].0 = TeamId("team-4712".into());
        for (p, n) in games[0].participants.iter_mut().zip(8150..) {
            p.player = PlayerId(format!("player-{n}"));
            p.team = TeamId(format!("team-{}", if n < 8155 { 4711 } else { 4712 }));
        }
        let mut s = played();
        s.us = Some(team("team-4711", "Team C9"));
        s.opponent = Some(team("team-4712", "Team TL"));
        let v = form_for(&s, &games, &[]).unwrap();
        assert_eq!(players(&v.form.games[0])[2], "C9 Mid");
        let mut form = v.form;
        form.date = "2026-12-29".into();
        form.them = " T1 / Academy ".into();
        form.patch = "  ".into();
        form.games[0].note = " Early dragons. ".into();

        let saved = games_from(&s, &v.us, &form, "b1", NOW, &[]).unwrap();
        assert_eq!(saved.len(), 1);
        let g = &saved[0];
        assert_eq!((g.id.as_str(), g.block.as_str(), g.game), ("b1-1", "b1", 1));
        assert_eq!(
            (g.us.as_str(), g.them.as_str()),
            ("Team C9", "T1 / Academy")
        );
        assert_eq!((g.patch.as_deref(), g.we_won), (None, Some(true)));
        assert_eq!(g.note, "Early dragons.");
        assert_eq!(g.draft.len(), 20);
        let entry = Entry {
            by: "Coach A".into(),
            at: NOW.into(),
        };
        assert_eq!(g.log, [entry]);
        let text = scrims::to_text(g).unwrap();
        for id in ["team-47", "player-8"] {
            assert!(!text.contains(id), "{id} in {text}");
        }
    }

    #[test]
    fn saving_a_changed_game_keeps_its_log() {
        let first = save(&dated("2026-12-29"), &[]).unwrap();
        let mut form = dated("2026-12-29");
        form.by = "Analyst B".into();
        let same = save(&form, &first).unwrap();
        assert_eq!(same, first, "a second try isn't a change");

        form.games[0].we_won = Some(false);
        let changed = save(&form, &first).unwrap();
        assert_eq!(changed[0].id, first[0].id);
        let by: Vec<_> = changed[0].log.iter().map(|e| e.by.as_str()).collect();
        assert_eq!(by, ["Coach A", "Analyst B"]);
    }

    #[test]
    fn what_decided_a_game_goes_into_the_file_and_back() {
        let mut s = played();
        finish_draft(&mut s, &champs());
        s.next_game(Some(false)).unwrap();
        let v = form_for(&s, &official(), &[]).unwrap();
        let mut form = v.form;
        assert_eq!(form.games.len(), 2);
        assert!(form.games.iter().all(|g| g.decided_by.is_none()));
        form.date = "2026-12-29".into();
        form.games[0].decided_by = Some(DecidedBy::Draft);
        let saved = games_from(&s, &v.us, &form, "b1", NOW, &[]).unwrap();
        let of = |g: &Scrim| (g.decided_by, g.format);
        assert_eq!(of(&saved[0]), (Some(DecidedBy::Draft), 2));
        assert_eq!(of(&saved[1]), (None, 1));
        let again = saved_form(&saved[0], &saved, &champs()).form;
        assert_eq!(again.games[0].decided_by, Some(DecidedBy::Draft));
    }

    #[test]
    fn taking_the_choice_back_is_a_change() {
        let plain = save(&dated("2026-12-29"), &[]).unwrap().remove(0);
        let mut form = dated("2026-12-29");
        assert_eq!(changed(&plain, &form, "later").unwrap(), plain);

        form.games[0].decided_by = Some(DecidedBy::Mistake);
        let chosen = changed(&plain, &form, "later").unwrap();
        assert_eq!(
            (chosen.decided_by, chosen.format, chosen.log.len()),
            (Some(DecidedBy::Mistake), 2, 2)
        );
        assert_eq!(changed(&chosen, &form, "still later").unwrap(), chosen);

        form.games[0].decided_by = None;
        let back = changed(&chosen, &form, "still later").unwrap();
        assert_eq!((back.decided_by, back.format, back.log.len()), (None, 1, 3));
    }

    #[test]
    fn a_form_for_other_games_is_refused() {
        let refused = Err("The series has changed. Open the form again.".into());
        let mut form = dated("2026-12-29");
        form.games[0].game = 2;
        assert_eq!(save(&form, &[]), refused);
        form.games.clear();
        assert_eq!(save(&form, &[]), refused);
    }

    #[test]
    fn what_is_missing_is_named_with_its_game() {
        let mut form = dated("2026-12-29");
        form.games[0].ours[2].player = "  ".into();
        assert_eq!(
            save(&form, &[]),
            Err("Game 1: it doesn't say who played Mid".into())
        );
        let mut form = dated("2026-12-29");
        form.games[0].ours[2].role = Role::Top;
        assert_eq!(
            save(&form, &[]),
            Err("Game 1: each team needs its five picks, one in each role".into())
        );
    }

    #[test]
    fn a_correction_keeps_the_draft() {
        let first = save(&dated("2026-12-29"), &[]).unwrap().remove(0);
        let mut form = dated("2026-12-29");
        form.by = "Analyst B".into();
        let same = changed(&first, &form, "later").unwrap();
        assert_eq!(same, first, "nothing but the log would differ");

        let game = &mut form.games[0];
        game.ours[0].role = Role::Jungle;
        game.ours[1].role = Role::Top;
        game.we_won = Some(false);
        // The side is never taken from the form.
        game.side = Side::Red;
        let new = changed(&first, &form, "later").unwrap();
        assert_eq!(
            (&new.draft, &new.id, &new.block, new.our_side),
            (&first.draft, &first.id, &first.block, first.our_side)
        );
        assert_eq!(new.we_won, Some(false));
        let by: Vec<_> = new.log.iter().map(|e| e.by.as_str()).collect();
        assert_eq!(by, ["Coach A", "Analyst B"]);
        assert_eq!(new.log[1].at, "later");

        form.them = "  ".into();
        assert_eq!(
            changed(&first, &form, "later"),
            Err("it doesn't say who the scrim was against".into())
        );
    }

    #[test]
    fn a_correction_for_another_game_is_refused() {
        let first = save(&dated("2026-12-29"), &[]).unwrap().remove(0);
        let refused = Err("The game has changed. Open it again.".into());
        let mut form = dated("2026-12-29");
        form.games.push(form.games[0].clone());
        assert_eq!(changed(&first, &form, "later"), refused);
        form.games.truncate(1);
        form.games[0].game = 2;
        assert_eq!(changed(&first, &form, "later"), refused);
        form.games.clear();
        assert_eq!(changed(&first, &form, "later"), refused);
    }
}

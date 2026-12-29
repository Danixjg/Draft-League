//! The draft being prepared: click to add picks and bans, undo, reset, play a best-of
//! series against a chosen team. Plain data around `DraftState`; no engine state.

use crate::draft_view::{
    draft_view, name_of, Advice, ChanceView, DraftView, LockedView, SeriesView,
};
use crate::models::Models;
use crate::scout::{club, GamesStatus, HOME_TEAM};
use crate::team_view::{find_team, team_view, KnownTeam, Later, TeamRef};
use champions::Champions;
use core_model::{ChampionId, GameRecord, Role, Side};
use draft_engine::{DraftState, NextGames, Series, SeriesGame, Teams};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub struct Sandbox {
    pub state: DraftState,
    /// The best-of series the current draft belongs to, if one was started.
    pub series: Option<Series>,
    /// Our team, once it was chosen. See [`Self::our_team`].
    pub us: Option<TeamRef>,
    /// The team we're preparing for. Kept until another one is chosen.
    pub opponent: Option<TeamRef>,
    /// What of the series on screen was saved as scrims; forgotten with the series.
    pub saved: Option<SavedBlock>,
}

/// The games of the series on screen that were saved as scrims.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SavedBlock {
    /// The block they were saved under, so that a later save goes on with it.
    pub id: String,
    /// The games as they were saved, from game 1: a game that differs was changed since.
    pub games: Vec<SeriesGame>,
}

/// What the match data knows about the two teams.
#[derive(Clone, Copy, Default)]
pub(crate) struct Known<'a> {
    pub us: Option<&'a KnownTeam>,
    pub them: Option<&'a KnownTeam>,
}

impl<'a> Known<'a> {
    /// By side, for the suggestions.
    pub fn teams(self, our_side: Side) -> Teams<'a> {
        let profile = |k: &'a KnownTeam| &k.profile;
        Teams::new(our_side, self.us.map(profile), self.them.map(profile))
    }
}

/// What the Draft screen opens on: game 1 of a Fearless best of 3, the usual
/// pro match a coach prepares for.
impl Default for Sandbox {
    fn default() -> Self {
        Self {
            series: Series::new(3).ok(),
            ..Self::new(Side::Blue)
        }
    }
}

impl Sandbox {
    pub fn new(our_side: Side) -> Self {
        Self {
            state: DraftState::new(our_side),
            series: None,
            us: None,
            opponent: None,
            saved: None,
        }
    }

    /// Our team: the one that was chosen, else [`HOME_TEAM`] unless it is the opponent.
    pub fn our_team(&self, games: &[GameRecord]) -> Option<TeamRef> {
        let home = || club(games, HOME_TEAM);
        let other = |t: &TeamRef| self.opponent.as_ref().is_none_or(|o| o.id != t.id);
        self.us.clone().or_else(|| home().filter(other))
    }

    pub fn set_us(&mut self, team: TeamRef) -> Result<(), String> {
        two_teams(Some(&team), self.opponent.as_ref())?;
        self.us = Some(team);
        Ok(())
    }

    pub fn set_opponent(&mut self, team: Option<TeamRef>) -> Result<(), String> {
        two_teams(self.us.as_ref(), team.as_ref())?;
        self.opponent = team;
        Ok(())
    }

    /// The Draft screen: this draft with suggestions, series and opponent.
    pub fn view(
        &self,
        models: &Models,
        games: &[GameRecord],
        status: &GamesStatus,
        champions: &Champions,
        role: Option<Role>,
    ) -> DraftView {
        let our_team = self.our_team(games);
        let find = |t: Option<&TeamRef>| t.and_then(|t| find_team(games, &t.id));
        let (us, them) = (find(our_team.as_ref()), find(self.opponent.as_ref()));
        let known = Known {
            us: us.as_ref(),
            them: them.as_ref(),
        };
        self.view_knowing(models, our_team.as_ref(), known, status, champions, role)
    }

    /// [`Self::view`] for `our_team`, with what is `known` about the teams.
    pub(crate) fn view_knowing(
        &self,
        models: &Models,
        our_team: Option<&TeamRef>,
        known: Known<'_>,
        status: &GamesStatus,
        champions: &Champions,
        role: Option<Role>,
    ) -> DraftView {
        let advice = Advice {
            model: &models.draft,
            stub: !models.draft_trained,
            teams: known.teams(self.state.our_side),
        };
        let mut view = draft_view(&self.state, advice, champions, role);
        view.series = self.series_view(champions).map(|s| SeriesView {
            chance: our_team.and_then(|t| self.chance(models, t, known)),
            ..s
        });
        let forecast = self.next_games(models, known);
        let team = |team: &TeamRef, known, side| {
            let series = self.series.as_ref();
            let later = forecast.as_ref().zip(series).map(|(forecast, s)| Later {
                forecast,
                side,
                game: s.game_number(),
                done: self.state.next_turn().is_none(),
                best_of: s.best_of(),
            });
            team_view(team, known, status, &self.state, series, later, champions)
        };
        let ours = self.state.our_side;
        view.us = our_team.map(|t| team(t, known.us, ours));
        let opponent = self.opponent.as_ref();
        view.opponent = opponent.map(|t| team(t, known.them, ours.opponent()));
        view.can_undo = self.can_undo();
        view
    }

    /// An empty draft with the sides and draft order of the one on screen, and the locks
    /// of `series`.
    fn fresh(&self, series: Option<&Series>) -> DraftState {
        let now = &self.state;
        let mut next = series.map_or_else(
            || DraftState::new(now.our_side),
            |s| s.next_game(now.our_side),
        );
        next.arrange(now.our_side, now.we_draft_first());
        next
    }

    /// Start the current game over. Inside an undecided series the Fearless locks stay;
    /// resetting a decided one ends it.
    pub fn reset(&mut self) {
        self.series = self.series.take().filter(|s| !s.is_over());
        if self.series.is_none() {
            self.saved = None;
        }
        self.state = self.fresh(self.series.as_ref());
    }

    /// Set our side and whether we draft first. What was entered stays, with the team
    /// whose turn it was.
    pub fn arrange(&mut self, our_side: Side, we_draft_first: bool) -> Result<(), String> {
        if self.series.as_ref().is_some_and(Series::is_over) {
            return Err("the series is over: undo first to change its last game".into());
        }
        self.state.arrange(our_side, we_draft_first);
        Ok(())
    }

    /// Start a best-of-`best_of` series from an empty draft.
    pub fn start_series(&mut self, best_of: u8) -> Result<(), String> {
        let series = Series::new(best_of).map_err(|e| e.to_string())?;
        self.start(series);
        Ok(())
    }

    /// Start a scrim of `games` games from an empty draft: all of them are played.
    pub fn start_scrim(&mut self, games: u8) -> Result<(), String> {
        let series = Series::scrim(games).map_err(|e| e.to_string())?;
        self.start(series);
        Ok(())
    }

    fn start(&mut self, series: Series) {
        self.state = self.fresh(Some(&series));
        self.series = Some(series);
        self.saved = None;
    }

    /// Record the finished draft (and its result, if known) and start the next game with
    /// the series' locks. Sides and draft order stay until they are changed. If that game
    /// decided the series, its draft stays: there is no next game.
    pub fn next_game(&mut self, we_won: Option<bool>) -> Result<(), String> {
        let series = self
            .series
            .as_mut()
            .ok_or_else(|| "no series in progress".to_string())?;
        series
            .finish_game(&self.state, we_won)
            .map_err(|e| e.to_string())?;
        let over = series.is_over();
        if !over {
            self.state = self.fresh(self.series.as_ref());
        }
        Ok(())
    }

    /// Leave the series: the current draft stays, without what earlier games left behind.
    pub fn end_series(&mut self) {
        self.series = None;
        self.saved = None;
        self.state.locked.clear();
        self.state.earlier_bans.clear();
    }

    /// Finished games that aren't saved, or were changed since: their numbers.
    pub fn unsaved(&self) -> Vec<u8> {
        let games = self.series.as_ref().map_or(&[][..], Series::games);
        let saved = self.saved.as_ref().map_or(&[][..], |b| &b.games);
        games
            .iter()
            .zip(1u8..)
            .enumerate()
            .filter(|&(place, (game, _))| saved.get(place) != Some(game))
            .map(|(_, (_, number))| number)
            .collect()
    }

    /// The block's id; the first call gives it `new`.
    pub fn block(&mut self, new: impl FnOnce() -> String) -> String {
        let block = self.saved.get_or_insert_with(|| SavedBlock {
            id: new(),
            games: Vec::new(),
        });
        block.id.clone()
    }

    /// Everything finished so far is saved now.
    pub fn mark_saved(&mut self) {
        if let Some((block, series)) = self.saved.as_mut().zip(self.series.as_ref()) {
            block.games = series.games().to_vec();
        }
    }

    /// The series as the Draft screen shows it.
    pub fn series_view(&self, champions: &Champions) -> Option<SeriesView> {
        let series = self.series.as_ref()?;
        let (wins, losses) = series.score();
        let over = series.is_over();
        // The locks of the game on screen, in game and draft order.
        let locked = series
            .used()
            .into_iter()
            .filter(|u| self.state.locked.contains(&u.champion))
            .map(|u| LockedView {
                name: name_of(champions, &u.champion),
                champion: u.champion.0,
                game: u.game,
                ours: u.ours,
            })
            .collect();
        // Once decided, the screen shows the last game played.
        let game = if over {
            u8::try_from(series.games().len()).unwrap_or(u8::MAX)
        } else {
            series.game_number()
        };
        Some(SeriesView {
            game,
            best_of: series.best_of(),
            wins,
            losses,
            locked,
            can_next: !over && self.state.next_turn().is_none(),
            // In a scrim the two teams agree on sides themselves.
            we_choose: series
                .we_choose()
                .filter(|_| !series.every_game() && !over && self.state.actions.is_empty()),
            over,
            chance: None,
            scrim: series.every_game(),
            unsaved: self.unsaved(),
            saved: self.saved.as_ref().is_some_and(|b| !b.games.is_empty()),
        })
    }

    /// Our chance in the series on screen, while it is undecided. A scrim has none: all
    /// its games are played, so there is no series to win.
    fn chance(&self, models: &Models, our_team: &TeamRef, known: Known<'_>) -> Option<ChanceView> {
        let series = self.series.as_ref();
        let series = series.filter(|s| !s.is_over() && !s.every_game())?;
        let (us, them) = known.us.zip(known.them)?;
        if !models.draft_trained {
            return None;
        }
        let chance = models
            .draft
            .series_chance(&us.profile, &them.profile, series);
        let percent = (chance * 100.0).round().clamp(1.0, 99.0) as u8;
        let name = &our_team.name;
        Some(ChanceView {
            percent,
            text: format!(
                "{name} win this series about {percent} times in 100, going by both teams' results \
                 and how many champions their players really play. The draft itself doesn't move it."
            ),
        })
    }

    /// The forecast for the games of the series that are left after this one.
    fn next_games<'a>(&self, models: &'a Models, known: Known<'_>) -> Option<NextGames<'a>> {
        let series = self.series.as_ref().filter(|s| !s.is_over())?;
        let more = series.game_number() < series.best_of() && models.draft_trained;
        let teams = known.teams(self.state.our_side);
        more.then(|| models.draft.next_games(&self.state, teams))
    }

    /// Ban or pick `champion` for the side to move.
    pub fn apply(&mut self, champions: &Champions, champion: &str) -> Result<(), String> {
        let id = ChampionId(champion.to_string());
        if champions.by_id(&id).is_none() {
            return Err(format!("unknown champion {champion}"));
        }
        let turn = self
            .state
            .next_turn()
            .ok_or_else(|| "the draft is complete".to_string())?;
        self.state
            .apply(turn.side, turn.kind, id)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// The side to move doesn't ban: time ran out, or a penalty took the ban.
    pub fn skip_ban(&mut self) -> Result<(), String> {
        let turn = self
            .state
            .next_turn()
            .ok_or_else(|| "the draft is complete".to_string())?;
        self.state
            .skip_ban(turn.side)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// `true` when [`Sandbox::undo`] would change something.
    pub fn can_undo(&self) -> bool {
        !self.state.actions.is_empty()
            || self.series.as_ref().is_some_and(|s| !s.games().is_empty())
    }

    /// Undo the last action; on an empty draft inside a series, reopen the
    /// previous game as it was finished. In a decided series, the draft on
    /// screen is the last game: undo first takes its result back.
    pub fn undo(&mut self) -> bool {
        if let Some(series) = self.series.as_mut().filter(|s| s.is_over()) {
            if let Some(last) = series.reopen_last_game() {
                self.state = last;
                return true;
            }
        }
        if self.state.undo().is_some() {
            return true;
        }
        match self.series.as_mut().and_then(Series::reopen_last_game) {
            Some(previous) => {
                self.state = previous;
                true
            }
            None => false,
        }
    }
}

fn two_teams(us: Option<&TeamRef>, them: Option<&TeamRef>) -> Result<(), String> {
    match (us, them) {
        (Some(us), Some(them)) if us.id == them.id => {
            Err(format!("{} can't play against itself", us.name))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod tests {
    use super::*;
    use core_model::ActionKind;
    use draft_engine::DraftModel;

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    #[test]
    fn starts_on_an_empty_draft_on_blue() {
        let s = Sandbox::default();
        assert_eq!(s.state.our_side, Side::Blue);
        assert!(s.state.actions.is_empty());
    }

    #[test]
    fn starts_in_game_1_of_a_fearless_best_of_3() {
        let v = Sandbox::default().series_view(&champs()).unwrap();
        assert_eq!((v.game, v.best_of), (1, 3));
        assert!(v.locked.is_empty() && !v.over);
    }

    #[test]
    fn apply_follows_the_turn_and_undo_reverts_it() {
        let c = champs();
        let mut s = Sandbox::new(Side::Red);
        s.apply(&c, "Ahri").unwrap();
        assert_eq!(s.state.actions[0].side, Side::Blue);
        assert_eq!(s.state.actions[0].kind, ActionKind::Ban);
        assert!(s.apply(&c, "Ahri").is_err(), "already banned");
        assert!(s.apply(&c, "NotAChampion").is_err());
        assert!(s.undo());
        assert!(s.state.actions.is_empty());
        assert!(!s.undo());
    }

    #[test]
    fn a_ban_can_be_skipped_but_not_a_pick() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.skip_ban().unwrap();
        s.apply(&c, "Ahri").unwrap();
        assert_eq!(s.state.actions[1].side, Side::Red, "blue's ban is used up");
        assert!(s.undo() && s.undo(), "like any other ban");
        assert!(s.state.actions.is_empty());
        for id in ["Ahri", "Zed", "Zyra", "Zoe", "Zac", "Yone"] {
            s.apply(&c, id).unwrap();
        }
        assert!(s.skip_ban().is_err());
        assert_eq!(s.state.actions.len(), 6);
    }

    /// Fill the rest of the draft with the first available champions.
    pub(crate) fn finish_draft(s: &mut Sandbox, c: &Champions) {
        let ids: Vec<String> = c.all().map(|x| x.id.0.clone()).collect();
        let mut i = 0;
        while s.state.next_turn().is_some() {
            if !s.state.is_unavailable(&ChampionId(ids[i].clone())) {
                s.apply(c, &ids[i]).unwrap();
            }
            i += 1;
        }
    }

    fn our_picks(s: &Sandbox) -> Vec<ChampionId> {
        s.state
            .picks(s.state.our_side)
            .into_iter()
            .cloned()
            .collect()
    }

    #[test]
    fn a_fearless_series_locks_earlier_picks_in_the_next_game() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        assert!(s.state.locked.is_empty());
        finish_draft(&mut s, &c);
        let game1 = our_picks(&s);
        s.next_game(Some(true)).unwrap();
        s.arrange(Side::Red, true).unwrap();
        assert!(s.state.actions.is_empty());
        assert_eq!(s.state.our_side, Side::Red);
        assert_eq!(s.state.locked.len(), 10);
        assert!(game1.iter().all(|p| s.state.locked.contains(p)));
        // A locked champion can't be banned or picked.
        assert!(s.apply(&c, &game1[0].0).is_err());
    }

    #[test]
    fn the_next_game_needs_a_finished_draft_and_a_series() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        assert!(s.next_game(None).is_err(), "no series");
        s.start_series(3).unwrap();
        s.apply(&c, "Ahri").unwrap();
        assert!(s.next_game(None).is_err(), "draft not finished");
        assert_eq!(s.state.actions.len(), 1);
        assert!(s.start_series(2).is_err());
    }

    #[test]
    fn reset_restarts_the_game_but_keeps_the_series_locks() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(None).unwrap();
        s.apply(&c, "Zyra").unwrap();
        s.reset();
        assert!(s.state.actions.is_empty());
        assert_eq!(s.state.locked.len(), 10);
        assert!(s.series.is_some());
    }

    #[test]
    fn undo_on_an_empty_game_reopens_the_previous_one() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        finish_draft(&mut s, &c);
        let game1 = s.state.actions.clone();
        s.next_game(None).unwrap();
        s.arrange(Side::Red, false).unwrap();
        assert!(s.can_undo(), "an empty game 2 can still go back to game 1");
        assert!(s.undo());
        assert_eq!(s.state.actions, game1);
        assert_eq!(s.state.our_side, Side::Blue);
        assert!(s.state.locked.is_empty());
        assert_eq!(s.series.as_ref().unwrap().game_number(), 1);
    }

    fn team(id: &str) -> TeamRef {
        TeamRef {
            id: id.into(),
            name: format!("Team {id}"),
        }
    }

    #[test]
    fn the_opponent_stays_until_another_is_chosen() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.opponent = Some(team("RED"));
        s.start_series(3).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        s.reset();
        s.undo();
        s.end_series();
        assert_eq!(s.opponent, Some(team("RED")));
    }

    fn models(c: &Champions) -> Models {
        Models::untrained(c)
    }

    fn ready() -> GamesStatus {
        status(crate::scout::GamesState::Ready)
    }

    fn status(state: crate::scout::GamesState) -> GamesStatus {
        GamesStatus {
            state,
            games: 0,
            message: None,
        }
    }

    /// Two games in which RED's bot laner picks Jinx.
    fn games() -> Vec<GameRecord> {
        [(1, "2026-01-10"), (2, "2026-01-17")]
            .map(|(n, date)| {
                let mut g = crate::testing::game(n, "LCS", date, "BLUE", "RED", Side::Red);
                g.participants[1].role = Some(Role::Bot);
                g.participants[1].name = "Ada".into();
                g
            })
            .into()
    }

    #[test]
    fn the_view_shows_the_opponent_and_their_habits_on_suggestions() {
        let c = champs();
        let (m, games) = (models(&c), games());
        let mut s = Sandbox::new(Side::Blue);
        assert_eq!(s.view(&m, &games, &ready(), &c, None).opponent, None);
        s.opponent = Some(team("RED"));
        let v = s.view(&m, &games, &ready(), &c, None);
        let o = v.opponent.unwrap();
        assert_eq!((o.games, o.latest.as_deref()), (2, Some("2026-01-17")));
        assert_eq!((o.players[0].name.as_str(), o.players[0].left), ("Ada", 1));

        // Their turn (red bans second): the ban RED makes in every game says so.
        s.apply(&c, "Zyra").unwrap();
        let trained = Models::trained(DraftModel::train(&games, &c));
        let v = s.view(&trained, &games, &ready(), &c, None);
        assert_eq!(v.suggestions_for, Some(Side::Red));
        let ahri = v.suggestions.iter().find(|s| s.champion == "Ahri").unwrap();
        let bans = ahri.their_bans.as_ref().unwrap();
        assert_eq!((bans.games, bans.of), (2, 2));
    }

    #[test]
    fn we_are_the_home_team_until_another_is_chosen() {
        let c = champs();
        let (m, mut games) = (models(&c), games());
        games[1].teams[0].1 = "Cloud9 Kia".into();
        let mut s = Sandbox::new(Side::Blue);
        let us = |s: &Sandbox, games: &[GameRecord]| {
            let view = s.view(&m, games, &ready(), &c, None);
            view.us.map(|t| (t.team.name, t.games))
        };
        assert_eq!(us(&s, &games), Some(("Cloud9 Kia".into(), 2)));
        assert_eq!(us(&s, &[]), None, "nobody to be yet");
        // Somebody else prepares against the home team.
        s.opponent = Some(team("BLUE"));
        assert_eq!(us(&s, &games), None);
        s.opponent = None;
        s.set_us(team("RED")).unwrap();
        assert_eq!(us(&s, &games), Some(("Team RED".into(), 2)));
        assert_eq!(us(&s, &[]), Some(("Team RED".into(), 0)), "chosen stays");
    }

    #[test]
    fn nobody_plays_against_themselves() {
        let mut s = Sandbox::new(Side::Blue);
        s.set_us(team("BLUE")).unwrap();
        s.set_opponent(Some(team("RED"))).unwrap();
        assert!(s.set_opponent(Some(team("BLUE"))).is_err());
        assert!(s.set_us(team("RED")).is_err());
        assert_eq!(
            (s.us.clone(), s.opponent.clone()),
            (Some(team("BLUE")), Some(team("RED")))
        );
        s.set_opponent(None).unwrap();
        s.set_us(team("RED")).unwrap();
    }

    #[test]
    fn our_players_count_for_our_picks_and_their_bans() {
        let c = champs();
        let mut games = games();
        // Our top laner plays K'Sante, theirs bans Ahri.
        for g in &mut games {
            g.participants[0].role = Some(Role::Top);
            g.participants[0].name = "Bo".into();
        }
        let trained = Models::trained(DraftModel::train(&games, &c));
        let mut s = Sandbox::new(Side::Blue);
        s.set_us(team("BLUE")).unwrap();
        s.set_opponent(Some(team("RED"))).unwrap();
        let of = |s: &Sandbox, champion: &str| {
            let v = s.view(&trained, &games, &ready(), &c, None);
            let x = v
                .suggestions
                .into_iter()
                .find(|x| x.champion == champion)
                .unwrap();
            x.players.into_iter().map(|p| p.name).collect::<Vec<_>>()
        };
        assert_eq!(of(&s, "Jinx"), ["Ada"], "our ban: what their player picks");
        s.apply(&c, "Zyra").unwrap();
        assert_eq!(of(&s, "KSante"), ["Bo"], "their ban: what ours picks");
        for ban in ["Zed", "Zoe", "Zac", "Yone", "Yuumi"] {
            s.apply(&c, ban).unwrap();
        }
        assert_eq!(of(&s, "KSante"), ["Bo"], "our pick");
        s.apply(&c, "Garen").unwrap();
        assert_eq!(of(&s, "Jinx"), ["Ada"], "their pick");
    }

    /// RED's bot laner, seen from a best of 5 against them.
    fn prepared(best_of: u8) -> (Sandbox, Models, Vec<GameRecord>) {
        let games = games();
        let trained = Models::trained(DraftModel::train(&games, &champs()));
        let mut s = Sandbox::new(Side::Blue);
        s.set_us(team("BLUE")).unwrap();
        s.set_opponent(Some(team("RED"))).unwrap();
        s.start_series(best_of).unwrap();
        (s, trained, games)
    }

    #[test]
    fn the_players_likely_champions_show_for_every_game_left() {
        let c = champs();
        let (mut s, m, games) = prepared(3);
        let ada = |s: &Sandbox| {
            let v = s.view(&m, &games, &ready(), &c, None);
            let ada = v.opponent.unwrap().players.remove(0);
            assert_eq!(ada.name, "Ada");
            ada.next
        };
        let next = ada(&s);
        let when: Vec<_> = next.iter().map(|g| (g.game, g.before)).collect();
        assert_eq!(when, [(2, 1), (3, 2)], "game 1 comes first");
        assert_eq!(next[0].champions.len(), 5);
        let jinx = &next[0].champions[0];
        assert_eq!((jinx.champion.as_str(), jinx.likely), ("Jinx", 100));
        assert_eq!(jinx.text, "Jinx: picked in 2 of 2 games, won 2");
        let other = &next[0].champions[1];
        assert!(other.likely < 100 && other.text.ends_with(": not in the player's latest 2 games"));

        // The draft is done: game 2 is next, and what was picked is gone.
        finish_draft(&mut s, &c);
        let next = ada(&s);
        assert_eq!(
            next.iter().map(|g| (g.game, g.before)).collect::<Vec<_>>(),
            [(2, 0), (3, 1)]
        );
        let picks: Vec<ChampionId> = [Side::Blue, Side::Red]
            .into_iter()
            .flat_map(|side| s.state.picks(side))
            .cloned()
            .collect();
        let picked = |x: &str| picks.iter().any(|p| p.0 == x);
        assert!(next
            .iter()
            .flat_map(|g| &g.champions)
            .all(|x| !picked(&x.champion)));
        // Nothing comes after the last game, a single draft, or without a model.
        s.next_game(Some(true)).unwrap();
        s.next_game(None).unwrap_err();
        s.end_series();
        assert!(ada(&s).is_empty());
        s.start_series(3).unwrap();
        let untrained = s.view(&models(&c), &games, &ready(), &c, None);
        assert!(untrained.opponent.unwrap().players[0].next.is_empty());
    }

    #[test]
    fn a_series_between_known_teams_shows_our_chance() {
        let c = champs();
        let (mut s, m, games) = prepared(3);
        let chance = |s: &Sandbox| {
            let v = s.view(&m, &games, &ready(), &c, None);
            v.series.unwrap().chance
        };
        let start = chance(&s).unwrap();
        assert!(start.percent < 50, "RED won both games: {}", start.percent);
        assert!(
            start.text.starts_with("Team BLUE win this series"),
            "{}",
            start.text
        );
        finish_draft(&mut s, &c);
        assert_eq!(chance(&s).unwrap(), start, "a draft doesn't move it");
        s.next_game(Some(true)).unwrap();
        assert!(chance(&s).unwrap().percent > start.percent, "a win does");
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        assert_eq!(chance(&s), None, "decided");

        let (mut s, m, games) = prepared(3);
        let v = s.view(&models(&c), &games, &ready(), &c, None);
        assert_eq!(v.series.unwrap().chance, None, "no model");
        s.set_opponent(None).unwrap();
        let v = s.view(&m, &games, &ready(), &c, None);
        assert_eq!(v.series.unwrap().chance, None, "nobody to play");

        let (mut s, m, games) = prepared(3);
        s.start_scrim(3).unwrap();
        let v = s.view(&m, &games, &ready(), &c, None);
        assert_eq!(v.series.unwrap().chance, None, "nobody wins a scrim block");
    }

    #[test]
    fn a_game_is_unsaved_until_saved_and_again_when_it_changes() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        assert!(s.unsaved().is_empty(), "nothing is finished");
        for _ in 0..2 {
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
        }
        assert_eq!(s.unsaved(), [1, 2]);
        assert_eq!(s.block(|| "b1".into()), "b1");
        assert_eq!(s.unsaved(), [1, 2], "an id alone saves nothing");
        let v = s.series_view(&c).unwrap();
        assert_eq!((v.unsaved, v.saved), (vec![1, 2], false));
        s.mark_saved();
        assert!(s.unsaved().is_empty());
        let v = s.series_view(&c).unwrap();
        assert_eq!((v.unsaved, v.saved), (vec![], true));
        assert_eq!(s.block(|| "b2".into()), "b1", "one id a block");
        // Game 2 again, lost this time.
        assert!(s.undo());
        assert!(s.unsaved().is_empty(), "a reopened game isn't finished");
        s.next_game(Some(false)).unwrap();
        assert_eq!(s.unsaved(), [2]);
        s.start_scrim(3).unwrap();
        assert_eq!(s.saved, None);
    }

    #[test]
    fn what_was_saved_is_forgotten_with_its_series() {
        let c = champs();
        let saved_game = |best_of| {
            let mut s = Sandbox::new(Side::Blue);
            s.start_series(best_of).unwrap();
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
            s.block(|| "b1".into());
            s.mark_saved();
            s
        };
        let mut s = saved_game(3);
        s.reset();
        assert!(s.saved.is_some(), "the series goes on");
        s.end_series();
        assert_eq!(s.saved, None);
        let mut s = saved_game(1);
        s.reset();
        assert_eq!(s.saved, None, "resetting a decided series ends it");
        let mut s = saved_game(3);
        s.start_series(3).unwrap();
        assert_eq!(s.saved, None);
    }

    #[test]
    fn a_scrim_goes_on_at_two_nil_with_all_locks() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        for _ in 0..2 {
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
        }
        let v = s.series_view(&c).unwrap();
        assert!(v.scrim && !v.over);
        assert_eq!((v.game, v.wins), (3, 2));
        assert_eq!(v.we_choose, None, "the two teams agree on sides themselves");
        assert_eq!(s.state.locked.len(), 20);
    }

    #[test]
    fn reset_in_a_scrim_at_two_nil_clears_only_the_game_on_screen() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        for _ in 0..2 {
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
        }
        s.apply(
            &c,
            &c.all()
                .find(|x| !s.state.is_unavailable(&x.id))
                .unwrap()
                .id
                .0,
        )
        .unwrap();
        s.reset();
        assert!(s.state.actions.is_empty());
        assert_eq!(s.state.locked.len(), 20);
        let v = s.series_view(&c).unwrap();
        assert!(v.scrim && !v.over);
        assert_eq!((v.game, v.wins, v.unsaved), (3, 2, vec![1, 2]));
    }

    #[test]
    fn the_view_says_why_a_team_has_no_players() {
        use crate::scout::GamesState::{Failed, Loading, NoData, Ready};
        let c = champs();
        let m = models(&c);
        let mut s = Sandbox::new(Side::Blue);
        s.opponent = Some(team("RED"));
        for (state, note) in [
            (NoData, "Teams need the match data (see Settings)."),
            (Loading, "Match data is still loading…"),
            (Failed, "The match data could not be read (see Settings)."),
            (Ready, "No games for this team."),
        ] {
            let o = s.view(&m, &[], &status(state), &c, None).opponent.unwrap();
            assert_eq!(o.team, team("RED"), "the name stays");
            assert_eq!(o.note.as_deref(), Some(note));
        }
    }

    #[test]
    fn ending_the_series_clears_what_it_left_behind() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(None).unwrap();
        s.end_series();
        assert!(s.series.is_none());
        assert!(s.state.locked.is_empty() && s.state.earlier_bans.is_empty());
    }

    #[test]
    fn the_series_view_names_locked_champions_and_who_played_them() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        assert!(s.series_view(&c).is_none());
        s.start_series(3).unwrap();
        let v = s.series_view(&c).unwrap();
        assert_eq!((v.game, v.best_of), (1, 3));
        assert!(v.locked.is_empty() && !v.can_next && !v.over);
        finish_draft(&mut s, &c);
        assert!(s.series_view(&c).unwrap().can_next);
        let game1 = our_picks(&s);
        s.next_game(Some(true)).unwrap();
        let v = s.series_view(&c).unwrap();
        assert_eq!((v.game, v.wins, v.losses), (2, 1, 0));
        assert_eq!(v.locked.len(), 10);
        let first = v.locked.iter().find(|l| l.champion == game1[0].0).unwrap();
        assert!(first.ours);
        assert_eq!(first.game, 1);
        assert_eq!(
            first.name,
            c.by_id(&game1[0]).unwrap().name,
            "locked champions show their names"
        );
        assert_eq!(v.locked.iter().filter(|l| l.ours).count(), 5);
    }

    #[test]
    fn a_decided_series_offers_no_next_game() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(1).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(false)).unwrap();
        let v = s.series_view(&c).unwrap();
        assert!(v.over);
        assert!(!v.can_next);
        assert!(s.next_game(None).is_err());
    }

    #[test]
    fn the_deciding_game_stays_on_screen_instead_of_an_empty_next_game() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        s.arrange(Side::Red, true).unwrap();
        finish_draft(&mut s, &c);
        let game2 = s.state.actions.clone();
        s.next_game(Some(true)).unwrap();
        // 2–0 in a best of 3: no game 3. The finished game 2 stays.
        assert_eq!(s.state.actions, game2);
        assert_eq!(s.state.our_side, Side::Red);
        let v = s.series_view(&c).unwrap();
        assert!(v.over && !v.can_next);
        assert_eq!((v.game, v.wins, v.losses), (2, 2, 0));
        // Game 2's own picks aren't shown as locked; game 1's are.
        assert_eq!(v.locked.len(), 10);
        assert!(v.locked.iter().all(|l| l.game == 1));
        // It's recorded, so its sides can't change under it.
        assert!(s.arrange(Side::Blue, true).is_err());
    }

    #[test]
    fn side_and_draft_order_are_kept_until_changed() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.arrange(Side::Red, true).unwrap();
        s.apply(&c, "Ahri").unwrap();
        assert_eq!(s.state.actions[0].side, Side::Red, "we ban first, on red");
        s.start_series(3).unwrap();
        for step in ["start", "reset", "next game"] {
            assert_eq!(s.state.our_side, Side::Red, "{step}");
            assert!(s.state.we_draft_first(), "{step}");
            match step {
                "start" => s.reset(),
                "reset" => {
                    finish_draft(&mut s, &c);
                    s.next_game(Some(false)).unwrap();
                }
                _ => {}
            }
        }
        // We lost game 1, so we choose, until the first ban.
        let we_choose = |s: &Sandbox| s.series_view(&c).unwrap().we_choose;
        assert_eq!(we_choose(&s), Some(true));
        s.apply(&c, "Zyra").unwrap();
        assert_eq!(we_choose(&s), None);
    }

    #[test]
    fn undo_after_the_deciding_game_takes_its_result_back() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(1).unwrap();
        finish_draft(&mut s, &c);
        let game1 = s.state.actions.clone();
        s.next_game(Some(false)).unwrap();
        // The decided game is on screen, not an empty next one.
        assert_eq!(s.state.actions, game1);
        assert!(s.series_view(&c).unwrap().over);
        assert!(s.can_undo());
        assert!(s.undo());
        // The same draft, unrecorded: the result can be entered again.
        assert_eq!(s.state.actions, game1);
        let v = s.series_view(&c).unwrap();
        assert!(!v.over && v.can_next);
        assert_eq!((v.game, v.wins, v.losses), (1, 0, 0));
    }

    #[test]
    fn reset_after_the_series_is_decided_ends_it() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(1).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        s.reset();
        assert!(s.series.is_none());
        assert!(s.state.actions.is_empty() && s.state.locked.is_empty());
    }
}

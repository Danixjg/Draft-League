//! How a team's drafts change through a series (the Scout screen): game 1, game 2, and
//! games 3 to 5, when Fearless has taken most favourites. The average of all teams stands
//! beside each share, because every team changes.

use crate::scout::{counts, ChampionCount, Tally};
use champions::Champions;
use core_model::{ActionKind, ChampionId, GameRecord, PlayerId, SeriesId, TeamId};
use draft_engine::{is_skipped_ban, POOL_GAMES};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

const STAGES: [&str; 3] = ["Game 1", "Game 2", "Games 3–5"];
/// A player's favourites: the champions picked most in their latest games.
const FAVOURITES: usize = 5;
/// Fewer known games say too little about a player's favourites.
const KNOWN_GAMES: usize = 20;
/// Champions listed for each stage.
const TOP: usize = 4;

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct StageView {
    pub name: String,
    pub games: u32,
    pub wins: u32,
    pub known_results: u32,
    /// Picks among the player's five favourites.
    pub favourites: Option<ShareView>,
    /// Picks the player hadn't made in their latest games.
    pub new: Option<ShareView>,
    /// Bans of the game before that were still open, and were made again.
    pub repeated_bans: Option<ShareView>,
    pub most_picked: Vec<ChampionCount>,
    pub most_banned: Vec<ChampionCount>,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ShareView {
    pub count: u32,
    pub of: u32,
    pub percent: i32,
    /// The same share for all teams, in percent.
    pub average: i32,
    pub text: String,
}

#[derive(Clone, Copy, Default)]
struct Share {
    count: u32,
    of: u32,
}

impl Share {
    fn add(&mut self, counts: bool) {
        self.count += u32::from(counts);
        self.of += 1;
    }

    fn percent(self) -> i32 {
        (100.0 * self.count as f32 / self.of.max(1) as f32).round() as i32
    }

    /// `what` finishes the sentence "7 of 20 …".
    fn view(self, all: Self, what: &str) -> Option<ShareView> {
        (self.of > 0).then(|| ShareView {
            count: self.count,
            of: self.of,
            percent: self.percent(),
            average: all.percent(),
            text: format!(
                "{} of {} {what}. All teams: {}%",
                self.count,
                self.of,
                all.percent()
            ),
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Shares {
    favourites: Share,
    new: Share,
    repeated_bans: Share,
}

#[derive(Default)]
struct Stage {
    games: u32,
    wins: u32,
    known_results: u32,
    shares: Shares,
    picks: BTreeMap<ChampionId, Tally>,
    bans: BTreeMap<ChampionId, Tally>,
}

/// What earlier games of a series left behind.
#[derive(Default)]
struct SoFar {
    locked: HashSet<ChampionId>,
    /// Each team's bans in its latest game.
    bans: HashMap<TeamId, HashSet<ChampionId>>,
}

/// The stages in which `team` has a game that `keeps` wants. `games` are in playing order;
/// all of them count for what players had picked before.
pub(crate) fn stages(
    games: &[GameRecord],
    team: &TeamId,
    keeps: impl Fn(&GameRecord) -> bool,
    champions: &Champions,
) -> Vec<StageView> {
    let mut theirs: [Stage; 3] = Default::default();
    let mut all = [Shares::default(); 3];
    let mut latest: HashMap<&PlayerId, VecDeque<&ChampionId>> = HashMap::new();
    let mut series: HashMap<(&SeriesId, u8), SoFar> = HashMap::new();
    for g in games.iter().filter(|g| g.game.valid) {
        let i = usize::from(g.game.game_number.clamp(1, 3)) - 1;
        let so_far = series
            .entry((&g.game.series_id, g.game.session))
            .or_default();
        let kept = keeps(g);
        for (id, _, side) in &g.teams {
            let bans: HashSet<ChampionId> = g
                .draft
                .actions
                .iter()
                .filter(|a| a.kind == ActionKind::Ban && a.side == *side && !is_skipped_ban(a))
                .map(|a| a.champion.clone())
                .collect();
            let mut shares = Shares::default();
            for ban in so_far.bans.get(id).into_iter().flatten() {
                if !so_far.locked.contains(ban) {
                    shares.repeated_bans.add(bans.contains(ban));
                }
            }
            for p in g.participants.iter().filter(|p| p.side == *side) {
                let known = latest.get(&p.player).filter(|x| x.len() >= KNOWN_GAMES);
                if let Some(known) = known {
                    shares
                        .favourites
                        .add(favourites(known).contains(&&p.champion));
                    shares.new.add(!known.contains(&&p.champion));
                }
            }
            if kept {
                all[i].add(&shares);
            }
            if kept && id == team {
                theirs[i].add(g, *side, &shares);
            }
            so_far.bans.insert(id.clone(), bans);
        }
        for p in &g.participants {
            so_far.locked.insert(p.champion.clone());
            let x = latest.entry(&p.player).or_default();
            x.push_front(&p.champion);
            x.truncate(POOL_GAMES);
        }
    }
    let named = STAGES.iter().zip(theirs).zip(all);
    named
        .filter(|((_, s), _)| s.games > 0)
        .map(|((name, s), all)| s.view(name, &all, champions))
        .collect()
}

/// The champions picked most. Of those picked as often, the ones picked last.
fn favourites<'a>(latest: &VecDeque<&'a ChampionId>) -> Vec<&'a ChampionId> {
    let mut picks: Vec<(&ChampionId, usize)> = Vec::new();
    for c in latest {
        match picks.iter_mut().find(|(x, _)| x == c) {
            Some((_, n)) => *n += 1,
            None => picks.push((*c, 1)),
        }
    }
    picks.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    picks.into_iter().take(FAVOURITES).map(|(c, _)| c).collect()
}

impl Shares {
    fn add(&mut self, more: &Shares) {
        for (mine, more) in [
            (&mut self.favourites, more.favourites),
            (&mut self.new, more.new),
            (&mut self.repeated_bans, more.repeated_bans),
        ] {
            mine.count += more.count;
            mine.of += more.of;
        }
    }
}

impl Stage {
    fn add(&mut self, g: &GameRecord, side: core_model::Side, shares: &Shares) {
        let won = u32::from(g.winner == Some(side));
        let known = u32::from(g.winner.is_some());
        self.games += 1;
        self.wins += won;
        self.known_results += known;
        self.shares.add(shares);
        for a in g
            .draft
            .actions
            .iter()
            .filter(|a| a.side == side && !is_skipped_ban(a))
        {
            if a.kind == ActionKind::Ban {
                self.bans.entry(a.champion.clone()).or_default().count += 1;
                continue;
            }
            let pick = self.picks.entry(a.champion.clone()).or_default();
            pick.count += 1;
            pick.wins += won;
            pick.known_results += known;
        }
    }

    fn view(self, name: &str, all: &Shares, champions: &Champions) -> StageView {
        let top = |map, what| {
            let mut v = counts(map, what, self.games, champions);
            v.truncate(TOP);
            v
        };
        let s = self.shares;
        StageView {
            name: name.into(),
            games: self.games,
            wins: self.wins,
            known_results: self.known_results,
            favourites: s.favourites.view(
                all.favourites,
                "picks were one of the player's five favourites",
            ),
            new: s.new.view(
                all.new,
                &format!("picks were new: not in the player's latest {POOL_GAMES} games"),
            ),
            repeated_bans: s.repeated_bans.view(
                all.repeated_bans,
                "bans of the game before came again, of those still open",
            ),
            most_picked: top(self.picks, "picked"),
            most_banned: top(self.bans, "banned"),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::testing::drafted_game;
    use core_model::Side;

    const A: [&str; 5] = ["Aatrox", "Vi", "Ahri", "Jinx", "Rell"];
    const B: [&str; 5] = ["Gnar", "Sejuani", "Azir", "Varus", "Nautilus"];
    const C: [&str; 5] = ["Jax", "Viego", "Syndra", "Ezreal", "Rakan"];
    const D: [&str; 5] = ["KSante", "XinZhao", "Orianna", "Kaisa", "Alistar"];

    /// Twenty single games in which X always picks A.
    fn habit() -> Vec<GameRecord> {
        let one = |n: usize| {
            let id = format!("h{n}");
            drafted_game((&id, 1), "2026-01-01", ["X", "Y"], [A, B], Side::Blue, None)
        };
        (0..20).map(one).collect()
    }

    fn view(games: &[GameRecord], team: &str) -> Vec<StageView> {
        let base = Champions::load_bundled().unwrap();
        let wanted = |g: &GameRecord| g.date.as_str() > "2026-01-01";
        stages(games, &TeamId(team.into()), wanted, &base)
    }

    fn share(s: &Option<ShareView>) -> (u32, u32) {
        s.as_ref().map(|s| (s.count, s.of)).unwrap()
    }

    #[test]
    fn a_team_leaves_its_favourites_as_the_series_goes_on() {
        let mut games = habit();
        let day = "2026-02-01";
        let teams = ["X", "Y"];
        let blue = Some(Side::Blue);
        games.push(drafted_game(("s", 1), day, teams, [A, B], Side::Blue, blue));
        games.push(drafted_game(("s", 2), day, teams, [C, D], Side::Blue, None));
        let v = view(&games, "X");
        let names: Vec<_> = v.iter().map(|s| (s.name.as_str(), s.games)).collect();
        assert_eq!(names, [("Game 1", 1), ("Game 2", 1)], "no game 3 yet");
        assert_eq!((v[0].wins, v[0].known_results), (1, 1));
        assert_eq!(v[1].known_results, 0);
        assert_eq!(share(&v[0].favourites), (5, 5));
        assert_eq!(share(&v[0].new), (0, 5));
        assert_eq!(share(&v[1].favourites), (0, 5));
        assert_eq!(share(&v[1].new), (5, 5));
        let one = v[1].new.as_ref().unwrap();
        assert_eq!((one.percent, one.average), (100, 100));
        assert_eq!(
            one.text,
            "5 of 5 picks were new: not in the player's latest 40 games. All teams: 100%"
        );
        assert_eq!(v[0].most_picked.len(), TOP);
        assert!(v[0]
            .most_picked
            .iter()
            .any(|c| c.text == "Aatrox: picked in 1 of 1 games, won 1"));
    }

    #[test]
    fn the_average_is_of_all_teams_in_the_same_games() {
        let mut games = habit();
        // X stays with its favourites, Y doesn't.
        let teams = ["X", "Y"];
        games.push(drafted_game(
            ("s", 1),
            "2026-02-01",
            teams,
            [A, C],
            Side::Blue,
            None,
        ));
        let of = |team| view(&games, team)[0].favourites.clone().unwrap();
        assert_eq!((of("X").percent, of("X").average), (100, 50));
        assert_eq!((of("Y").percent, of("Y").average), (0, 50));
    }

    #[test]
    fn repeated_bans_count_only_what_could_be_banned_again() {
        // Every invented draft has the same bans: X's are Zed, Zyra, Zoe, Zac and Yasuo.
        let teams = ["X", "Y"];
        let mut second = [C, D];
        let day = "2026-02-01";
        let one = drafted_game(("s", 1), day, teams, [A, B], Side::Blue, None);
        let two = drafted_game(("s", 2), day, teams, second, Side::Blue, None);
        let v = view(&[one.clone(), two], "X");
        assert!(v[0].repeated_bans.is_none(), "nothing came before game 1");
        assert_eq!(share(&v[1].repeated_bans), (5, 5));

        // Game 3: Y picked Zed in game 2, and X lets Zyra through.
        second[1][2] = "Lux";
        let mut two = drafted_game(("s", 2), day, teams, second, Side::Blue, None);
        two.participants[7].champion = ChampionId("Zed".into());
        let mut three = drafted_game(("s", 3), day, teams, [A, B], Side::Blue, None);
        for a in &mut three.draft.actions {
            if a.champion.0 == "Zyra" {
                a.champion = ChampionId("Lulu".into());
            }
        }
        let v = view(&[one, two, three], "X");
        assert_eq!(v[2].name, "Games 3–5");
        assert_eq!(share(&v[2].repeated_bans), (3, 4));
    }

    #[test]
    fn bans_and_players_belong_to_the_team_not_to_the_side() {
        let mut games = habit();
        let day = "2026-02-01";
        games.push(drafted_game(
            ("s", 1),
            day,
            ["X", "Y"],
            [A, B],
            Side::Blue,
            None,
        ));
        // X is red now and gets the bans that belong to red.
        games.push(drafted_game(
            ("s", 2),
            day,
            ["Y", "X"],
            [C, A],
            Side::Blue,
            None,
        ));
        let v = view(&games, "X");
        assert_eq!(share(&v[1].favourites), (5, 5));
        assert_eq!(share(&v[1].repeated_bans), (0, 5));
    }

    #[test]
    fn favourites_are_the_most_picked_then_the_latest() {
        let ids =
            ["Zed", "Ahri", "Lux", "Ahri", "Yone", "Azir", "Syndra"].map(|c| ChampionId(c.into()));
        let latest: VecDeque<&ChampionId> = ids.iter().collect();
        let names: Vec<_> = favourites(&latest).iter().map(|c| c.0.as_str()).collect();
        assert_eq!(names, ["Ahri", "Zed", "Lux", "Yone", "Azir"]);
    }

    #[test]
    fn a_player_without_enough_games_says_nothing() {
        let day = "2026-02-01";
        let g = drafted_game(("s", 1), day, ["X", "Y"], [A, B], Side::Blue, None);
        let v = view(&[g], "X");
        assert!(v[0].favourites.is_none() && v[0].new.is_none());
        assert!(
            view(&habit(), "X").is_empty(),
            "none of the games is wanted"
        );
    }
}

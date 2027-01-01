//! The Scrims screen (specs/14-scrims.md, "Scrims"): the saved games as a list that can
//! be narrowed down, and one of them opened.

use crate::draft_view::{name_of, side_view, SideView};
use crate::scrim_form::{newest_first, saved_form, saved_picks, PickForm, ScrimFormView};
use champions::Champions;
use core_model::{ChampionId, Side};
use scrims::{DecidedBy, Scrim};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};

/// What the list is narrowed to; `None` narrows nothing.
#[derive(Deserialize, specta::Type, Clone, Debug, Default, PartialEq, Eq)]
pub struct ScrimFilter {
    pub them: Option<String>,
    pub patch: Option<String>,
    /// One of ours, by name.
    pub player: Option<String>,
    /// The id of a champion one of ours picked; with `player`, that player picked it.
    pub champion: Option<String>,
    pub decided_by: Option<DecidedBy>,
}

impl ScrimFilter {
    fn keeps(&self, s: &Scrim) -> bool {
        let them = self.them.as_ref().is_none_or(|t| *t == s.them);
        let patch = self.patch.is_none() || self.patch == s.patch;
        // One pick has to fit both.
        let pick = (self.player.is_none() && self.champion.is_none())
            || s.picks.iter().any(|p| {
                p.side == s.our_side
                    && (self.player.is_none() || self.player == p.player)
                    && self.champion.as_ref().is_none_or(|c| *c == p.champion.0)
            });
        let how = self.decided_by.is_none() || self.decided_by == s.decided_by;
        them && patch && pick && how
    }
}

/// One game in the list.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ScrimRow {
    pub id: String,
    pub date: String,
    pub them: String,
    pub game: u8,
    pub side: Side,
    pub we_won: Option<bool>,
    /// Our picks, from Top to Support.
    pub ours: Vec<PickForm>,
    /// Who entered it.
    pub by: String,
    /// The row as a sentence.
    pub text: String,
}

/// The list and what it can be narrowed by.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ScrimsView {
    /// All saved games.
    pub total: u32,
    /// The games of the list, those of them we won, and those with a result.
    pub games: u32,
    pub wins: u32,
    pub known_results: u32,
    /// How the lost games of the list were lost; empty while none of them says.
    pub lost: Vec<LostBy>,
    /// Newest first.
    pub rows: Vec<ScrimRow>,
    pub opponents: Vec<String>,
    /// Newest first.
    pub patches: Vec<String>,
    /// Our players.
    pub players: Vec<String>,
    /// What we picked.
    pub champions: Vec<ChampionOption>,
    /// Where the files are.
    pub folder: String,
    /// Files that aren't games this app can read, as "name: why".
    pub unreadable: Vec<String>,
}

/// The lost games that one thing decided.
#[derive(Serialize, specta::Type, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LostBy {
    /// `None` for those that don't say.
    pub by: Option<DecidedBy>,
    pub games: u32,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ChampionOption {
    pub id: String,
    pub name: String,
}

/// One opened game.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct ScrimView {
    pub row: ScrimRow,
    pub blue: SideView,
    pub red: SideView,
    pub log: Vec<LogLine>,
    /// The game as a form, to correct it with.
    pub edit: ScrimFormView,
}

#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    /// "Entered", then "Changed".
    pub what: String,
    pub by: String,
    pub at: String,
}

/// The Scrims screen. The choices come from all games, the counts from those that
/// `filter` keeps.
pub fn scrims_view(
    scrims: &[Scrim],
    unreadable: Vec<String>,
    folder: String,
    filter: &ScrimFilter,
    champions: &Champions,
) -> ScrimsView {
    let kept: Vec<&Scrim> = newest_first(scrims)
        .into_iter()
        .filter(|s| filter.keeps(s))
        .collect();
    let wins = kept.iter().filter(|s| s.we_won == Some(true)).count();
    let known = kept.iter().filter(|s| s.we_won.is_some()).count();
    let opponents: BTreeSet<&str> = scrims.iter().map(|s| s.them.as_str()).collect();
    let players: BTreeSet<&str> = scrims
        .iter()
        .flat_map(|s| s.picks.iter().filter(|p| p.side == s.our_side))
        .filter_map(|p| p.player.as_deref())
        .collect();
    ScrimsView {
        total: count(scrims.len()),
        games: count(kept.len()),
        wins: count(wins),
        known_results: count(known),
        lost: lost_games(&kept),
        rows: kept.iter().map(|s| row(s, champions)).collect(),
        opponents: opponents.into_iter().map(str::to_string).collect(),
        patches: patches(scrims),
        players: players.into_iter().map(str::to_string).collect(),
        champions: our_champions(scrims, champions),
        folder,
        unreadable,
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The lost ones of `games` by what decided them, last those that don't say. Counts of
/// zero are left out; empty while none of them says.
fn lost_games(games: &[&Scrim]) -> Vec<LostBy> {
    use DecidedBy::{Draft, EarlyGame, Fight, Mistake};
    let lost = || games.iter().filter(|s| s.we_won == Some(false));
    if lost().all(|s| s.decided_by.is_none()) {
        return Vec::new();
    }
    [
        Some(Draft),
        Some(EarlyGame),
        Some(Fight),
        Some(Mistake),
        None,
    ]
    .into_iter()
    .map(|by| LostBy {
        by,
        games: count(lost().filter(|s| s.decided_by == by).count()),
    })
    .filter(|l| l.games > 0)
    .collect()
}

/// The game opened: its draft, who entered and changed it, and the form to correct it
/// with. The names to choose from come from it and `others`.
pub fn scrim_view(
    scrim: &Scrim,
    others: &[Scrim],
    champions: &Champions,
) -> Result<ScrimView, String> {
    let state = scrim.state().map_err(|e| e.to_string())?;
    let side = |side: Side| side_view(&state, None, side, champions);
    let log = scrim.log.iter().enumerate().map(|(i, entry)| LogLine {
        what: if i == 0 { "Entered" } else { "Changed" }.into(),
        by: entry.by.clone(),
        at: entry.at.clone(),
    });
    Ok(ScrimView {
        row: row(scrim, champions),
        blue: side(Side::Blue),
        red: side(Side::Red),
        log: log.collect(),
        edit: saved_form(scrim, others, champions),
    })
}

fn row(s: &Scrim, champions: &Champions) -> ScrimRow {
    let ours = saved_picks(s, true, champions);
    let by = s.log.first().map_or_else(String::new, |e| e.by.clone());
    let side = match s.our_side {
        Side::Blue => "blue",
        Side::Red => "red",
    };
    let result = match s.we_won {
        Some(true) => "won",
        Some(false) => "lost",
        None => "result not entered",
    };
    let names: Vec<&str> = ours.iter().map(|p| p.name.as_str()).collect();
    let text = format!(
        "{}, game {} against {} on {side} side, {result}: {}. Entered by {by}.",
        s.date,
        s.game,
        s.them,
        names.join(", ")
    );
    ScrimRow {
        id: s.id.clone(),
        date: s.date.clone(),
        them: s.them.clone(),
        game: s.game,
        side: s.our_side,
        we_won: s.we_won,
        ours,
        by,
        text,
    }
}

/// Each patch once, the newest first: by its numbers, so that 16.10 comes after 16.9.
fn patches(scrims: &[Scrim]) -> Vec<String> {
    let distinct: HashSet<&str> = scrims.iter().filter_map(|s| s.patch.as_deref()).collect();
    let mut sorted: Vec<&str> = distinct.into_iter().collect();
    sorted.sort_by_key(|patch| {
        let numbers: Vec<Option<u32>> = patch.split('.').map(|n| n.parse().ok()).collect();
        Reverse((numbers, *patch))
    });
    sorted.into_iter().map(str::to_string).collect()
}

/// Every champion one of ours picked, by name.
fn our_champions(scrims: &[Scrim], champions: &Champions) -> Vec<ChampionOption> {
    let ids: HashSet<&ChampionId> = scrims
        .iter()
        .flat_map(|s| s.picks.iter().filter(|p| p.side == s.our_side))
        .map(|p| &p.champion)
        .collect();
    let mut list: Vec<ChampionOption> = ids
        .into_iter()
        .map(|id| ChampionOption {
            id: id.0.clone(),
            name: name_of(champions, id),
        })
        .collect();
    list.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    list
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use champions::Champions;
    use core_model::{ActionKind, ChampionId, Side};
    use draft_engine::{DraftState, ROLES};
    use scrims::{Entry, Played, Scrim, Taken};

    const OURS: [&str; 5] = ["Gnar", "Vi", "Azir", "Ashe", "Neeko"];
    const THEIRS: [&str; 5] = ["Rumble", "Sejuani", "Ahri", "Jinx", "Rakan"];

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    /// Game `game` of `block` against Team X, us on blue, won. The first ban is skipped.
    /// Our five are Player A to E from Top to Support.
    fn scrim(block: &str, game: u8, date: &str) -> Scrim {
        let mut state = DraftState::new(Side::Blue);
        let mut bans = [
            "Zed", "Yone", "Zyra", "Yorick", "Zoe", "Yuumi", "Zac", "Zeri", "Yasuo",
        ]
        .into_iter();
        let mut draft = Vec::new();
        while let Some(turn) = state.next_turn() {
            let champion = match turn.kind {
                ActionKind::Ban if draft.is_empty() => None,
                ActionKind::Ban => bans.next(),
                ActionKind::Pick => {
                    let five = if turn.side == Side::Blue {
                        OURS
                    } else {
                        THEIRS
                    };
                    Some(five[state.count(turn.side, turn.kind)])
                }
            };
            let champion = champion.map(|c| ChampionId(c.into()));
            match &champion {
                Some(c) => drop(state.apply(turn.side, turn.kind, c.clone()).unwrap()),
                None => drop(state.skip_ban(turn.side).unwrap()),
            }
            draft.push(Taken {
                side: turn.side,
                kind: turn.kind,
                champion,
            });
        }
        let mut picks = Vec::new();
        for (side, five) in [(Side::Blue, OURS), (Side::Red, THEIRS)] {
            for ((champion, role), letter) in five.into_iter().zip(ROLES).zip('A'..) {
                picks.push(Played {
                    side,
                    role,
                    champion: ChampionId(champion.into()),
                    player: (side == Side::Blue).then(|| format!("Player {letter}")),
                });
            }
        }
        let scrim = Scrim {
            format: scrims::format_of(None),
            id: scrims::id(block, game),
            block: block.into(),
            game,
            date: date.into(),
            patch: Some("16.23".into()),
            us: "Team C9".into(),
            them: "Team X".into(),
            our_side: Side::Blue,
            draft,
            picks,
            we_won: Some(true),
            decided_by: None,
            note: String::new(),
            log: vec![Entry {
                by: "Coach A".into(),
                at: "2026-12-29T18:42:00.000Z".into(),
            }],
        };
        scrim.check().unwrap();
        scrim
    }

    fn view(scrims: &[Scrim], filter: &ScrimFilter) -> ScrimsView {
        scrims_view(scrims, Vec::new(), "folder".into(), filter, &champs())
    }

    fn all(scrims: &[Scrim]) -> ScrimsView {
        view(scrims, &ScrimFilter::default())
    }

    fn ids(v: &ScrimsView) -> Vec<&str> {
        v.rows.iter().map(|r| r.id.as_str()).collect()
    }

    fn counts(v: &ScrimsView) -> (u32, u32, u32) {
        (v.games, v.wins, v.known_results)
    }

    /// Game 1 against Team X: won, lost. Against Team Y: won, no result.
    fn four() -> Vec<Scrim> {
        let mut four = vec![
            scrim("a", 1, "2026-12-01"),
            scrim("a", 2, "2026-12-01"),
            scrim("b", 1, "2026-12-02"),
            scrim("b", 2, "2026-12-02"),
        ];
        four[1].we_won = Some(false);
        four[2].them = "Team Y".into();
        four[3].them = "Team Y".into();
        four[3].we_won = None;
        four
    }

    #[test]
    fn the_newest_game_is_first() {
        let mut games = [
            scrim("b", 1, "2026-12-01"),
            scrim("a", 1, "2026-12-02"),
            scrim("b", 2, "2026-12-01"),
            scrim("c", 1, "2026-12-01"),
        ];
        // Block c was entered before block b on that day, whatever their ids say.
        games[3].log[0].at = "2026-12-01T10:00:00.000Z".into();
        for i in [0, 2] {
            games[i].log[0].at = "2026-12-01T18:00:00.000Z".into();
        }
        assert_eq!(ids(&all(&games)), ["a-1", "b-2", "b-1", "c-1"]);
    }

    #[test]
    fn filters_narrow_the_games_and_their_wins() {
        let games = four();
        let v = all(&games);
        assert_eq!((v.total, counts(&v)), (4, (4, 2, 3)));
        assert_eq!(v.opponents, ["Team X", "Team Y"]);
        assert_eq!(v.folder, "folder");
        let filter = ScrimFilter {
            them: Some("Team X".into()),
            ..Default::default()
        };
        let v = view(&games, &filter);
        assert_eq!((v.total, counts(&v)), (4, (2, 1, 2)));
        assert_eq!(v.opponents, ["Team X", "Team Y"], "choices from all games");
    }

    #[test]
    fn a_player_and_a_champion_mean_that_player_on_it() {
        let mut games = [scrim("a", 1, "2026-12-01"), scrim("a", 2, "2026-12-01")];
        games[1].picks[2].player = Some("Player F".into());
        let player = Some("Player C".to_string());
        let champion = Some("Azir".to_string());
        let filter = ScrimFilter {
            player: player.clone(),
            champion: champion.clone(),
            ..Default::default()
        };
        assert_eq!(ids(&view(&games, &filter)), ["a-1"]);
        let filter = ScrimFilter {
            champion,
            ..Default::default()
        };
        assert_eq!(view(&games, &filter).games, 2);
        let filter = ScrimFilter {
            player,
            champion: Some("Vi".into()),
            ..Default::default()
        };
        assert_eq!(view(&games, &filter).games, 0, "another of ours played it");
        let v = all(&games);
        assert_eq!(v.players[2..4], ["Player C", "Player D"]);
        assert_eq!(v.players.len(), 6);
        let names: Vec<_> = v.champions.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Ashe", "Azir", "Gnar", "Neeko", "Vi"], "ours only");
    }

    #[test]
    fn patches_are_sorted_by_number() {
        let mut games = four();
        for (game, patch) in games.iter_mut().zip(["16.9", "16.10", "16.9", ""]) {
            game.patch = (!patch.is_empty()).then(|| patch.to_string());
        }
        assert_eq!(all(&games).patches, ["16.10", "16.9"]);
        let filter = ScrimFilter {
            patch: Some("16.9".into()),
            ..Default::default()
        };
        assert_eq!(ids(&view(&games, &filter)), ["b-1", "a-1"]);
    }

    #[test]
    fn a_champion_only_they_picked_is_no_match() {
        let filter = ScrimFilter {
            champion: Some("Ahri".into()),
            ..Default::default()
        };
        let v = view(&four(), &filter);
        assert_eq!((v.total, counts(&v)), (4, (0, 0, 0)));
    }

    #[test]
    fn lost_games_are_counted_by_what_decided_them() {
        let mut games: Vec<Scrim> = (1..=7).map(|n| scrim("a", n, "2026-12-01")).collect();
        let how = [
            Some(DecidedBy::Mistake),
            None,
            Some(DecidedBy::Fight),
            Some(DecidedBy::Draft),
            Some(DecidedBy::Draft),
            Some(DecidedBy::EarlyGame),
        ];
        for (game, by) in games.iter_mut().zip(how) {
            (game.we_won, game.decided_by) = (Some(false), by);
        }
        // A win doesn't count here, whatever decided it.
        games[6].decided_by = Some(DecidedBy::Fight);
        let lost = |v: &ScrimsView| v.lost.iter().map(|l| (l.by, l.games)).collect::<Vec<_>>();
        assert_eq!(
            lost(&all(&games)),
            [
                (Some(DecidedBy::Draft), 2),
                (Some(DecidedBy::EarlyGame), 1),
                (Some(DecidedBy::Fight), 1),
                (Some(DecidedBy::Mistake), 1),
                (None, 1)
            ]
        );
        let filter = ScrimFilter {
            decided_by: Some(DecidedBy::Draft),
            ..Default::default()
        };
        let v = view(&games, &filter);
        assert_eq!(
            (ids(&v), lost(&v)),
            (vec!["a-5", "a-4"], vec![(Some(DecidedBy::Draft), 2)])
        );
    }

    #[test]
    fn nothing_is_said_about_lost_games_when_nobody_entered_why() {
        assert!(
            all(&four()).lost.is_empty(),
            "one is lost, without the choice"
        );
    }

    #[test]
    fn a_won_game_says_nothing_about_lost_ones() {
        let mut games = [scrim("a", 1, "2026-12-01"), scrim("a", 2, "2026-12-01")];
        games[0].decided_by = Some(DecidedBy::Fight);
        assert!(all(&games).lost.is_empty());
    }

    #[test]
    fn a_row_reads_as_a_sentence() {
        let mut game = scrim("a", 2, "2026-12-29");
        // However the file lists them, a row goes from Top to Support.
        game.picks.reverse();
        let v = all(std::slice::from_ref(&game));
        assert_eq!(
            v.rows[0].text,
            "2026-12-29, game 2 against Team X on blue side, won: \
             Gnar, Vi, Azir, Ashe, Neeko. Entered by Coach A."
        );
        assert_eq!(v.rows[0].by, "Coach A");
        for (we_won, says) in [(Some(false), "side, lost:"), (None, "result not entered:")] {
            game.we_won = we_won;
            let text = all(std::slice::from_ref(&game)).rows.remove(0).text;
            assert!(text.contains(says), "{text}");
        }
    }

    #[test]
    fn an_opened_game_shows_its_draft_and_who_changed_it() {
        let mut game = scrim("a", 1, "2026-12-29");
        game.note = "Early dragons.".into();
        game.log.push(Entry {
            by: "Analyst B".into(),
            at: "later".into(),
        });
        let mut other = scrim("b", 1, "2026-12-30");
        other.them = "Team Y".into();
        other.picks[2].player = Some("Player F".into());
        let v = scrim_view(&game, &[game.clone(), other], &champs()).unwrap();
        assert_eq!(v.blue.bans[0].name.as_deref(), Some("No ban"));
        assert_eq!(v.red.bans[0].name.as_deref(), Some("Zed"));
        assert!(v.blue.ours && v.blue.first && !v.red.ours);
        assert_eq!(v.red.picks[0].name.as_deref(), Some("Rumble"));
        assert_eq!(v.row.by, "Coach A");
        let log: Vec<_> = v
            .log
            .iter()
            .map(|l| (l.what.as_str(), l.by.as_str(), l.at.as_str()))
            .collect();
        assert_eq!(
            log,
            [
                ("Entered", "Coach A", "2026-12-29T18:42:00.000Z"),
                ("Changed", "Analyst B", "later")
            ]
        );
        let edit = &v.edit;
        assert_eq!(
            (
                edit.us.as_str(),
                edit.form.them.as_str(),
                edit.form.by.as_str()
            ),
            ("Team C9", "Team X", "")
        );
        assert_eq!(
            (edit.form.date.as_str(), edit.form.patch.as_str()),
            ("2026-12-29", "16.23")
        );
        let filled = &edit.form.games[0];
        assert_eq!(
            (filled.game, filled.side, filled.we_won),
            (1, Side::Blue, Some(true))
        );
        assert_eq!(filled.note, "Early dragons.");
        assert_eq!(filled.ours[2].player, "Player C");
        assert_eq!(filled.theirs[2].champion, "Ahri");
        assert_eq!(edit.opponents, ["Team Y", "Team X"], "newest first");
        assert_eq!(edit.players[2], "Player F");
    }
}

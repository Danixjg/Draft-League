//! The draft as text, so a series being prepared survives closing the app.

use crate::sandbox::{Sandbox, SavedBlock};
use crate::team_view::TeamRef;
use champions::Champions;
use core_model::{DraftAction, Side};
use draft_engine::{is_skipped_ban, DraftState, Series};
use serde::{Deserialize, Serialize};

/// What is saved. The Fearless locks aren't stored: they follow from the
/// series' earlier games, so the two can't disagree.
#[derive(Serialize, Deserialize)]
struct SavedDraft {
    our_side: Side,
    /// Files from before 2026 rules were supported don't say: blue drafted first.
    #[serde(default = "blue")]
    first: Side,
    actions: Vec<DraftAction>,
    series: Option<Series>,
    opponent: Option<TeamRef>,
    /// Files from before our team could be chosen don't say.
    #[serde(default)]
    us: Option<TeamRef>,
    /// Files from before scrims could be saved don't say.
    #[serde(default)]
    saved: Option<SavedBlock>,
}

fn blue() -> Side {
    Side::Blue
}

impl SavedDraft {
    fn of(s: &Sandbox) -> Self {
        Self {
            our_side: s.state.our_side,
            first: s.state.first,
            actions: s.state.actions.clone(),
            series: s.series.clone(),
            opponent: s.opponent.clone(),
            us: s.us.clone(),
            saved: s.saved.clone(),
        }
    }

    /// Replays the draft through the usual rules, so an edited or outdated file
    /// is an error and never a draft the app couldn't have made.
    fn restore(self, champions: &Champions) -> Result<Sandbox, String> {
        let start = |mut draft: DraftState| {
            draft.arrange(self.our_side, self.first == self.our_side);
            draft
        };
        let state = match &self.series {
            // A decided series shows its last game, which the series holds itself.
            Some(series) if series.is_over() => series
                .clone()
                .reopen_last_game()
                .ok_or("a decided series without games")?,
            Some(series) => {
                let draft = start(series.next_game(self.our_side));
                replay(draft, self.actions, champions)?
            }
            None => {
                let draft = start(DraftState::new(self.our_side));
                replay(draft, self.actions, champions)?
            }
        };
        Ok(Sandbox {
            state,
            series: self.series,
            opponent: self.opponent,
            us: self.us,
            saved: self.saved,
        })
    }
}

/// `draft` with `actions` applied in order.
fn replay(
    mut draft: DraftState,
    actions: Vec<DraftAction>,
    champions: &Champions,
) -> Result<DraftState, String> {
    for a in actions {
        if !is_skipped_ban(&a) && champions.by_id(&a.champion).is_none() {
            return Err(format!("unknown champion {}", a.champion));
        }
        draft
            .apply(a.side, a.kind, a.champion)
            .map_err(|e| e.to_string())?;
    }
    Ok(draft)
}

/// The sandbox as JSON.
pub fn to_json(sandbox: &Sandbox) -> Result<String, String> {
    serde_json::to_string_pretty(&SavedDraft::of(sandbox)).map_err(|e| e.to_string())
}

/// The sandbox [`to_json`] wrote.
pub fn from_json(json: &str, champions: &Champions) -> Result<Sandbox, String> {
    let saved: SavedDraft = serde_json::from_str(json).map_err(|e| e.to_string())?;
    saved.restore(champions)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::sandbox::tests::finish_draft;

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    fn round_trip(s: &Sandbox) -> Sandbox {
        from_json(&to_json(s).unwrap(), &champs()).unwrap()
    }

    #[test]
    fn a_single_draft_comes_back_with_its_skipped_ban() {
        let mut s = Sandbox::new(Side::Red);
        s.skip_ban().unwrap();
        s.apply(&champs(), "Jinx").unwrap();
        assert_eq!(round_trip(&s), s);
    }

    #[test]
    fn a_series_in_progress_comes_back_with_its_locks_and_score() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(5).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        s.arrange(Side::Red, true).unwrap();
        s.apply(&c, "Zyra").unwrap();
        let back = round_trip(&s);
        assert_eq!(back.state.locked.len(), 10);
        assert_eq!(back, s);
    }

    #[test]
    fn the_teams_come_back() {
        let team = |id: &str| TeamRef {
            id: id.into(),
            name: format!("Team {id}"),
        };
        let mut s = Sandbox::new(Side::Blue);
        s.opponent = Some(team("T1"));
        s.us = Some(team("C9"));
        assert_eq!(round_trip(&s), s);
    }

    #[test]
    fn a_draft_saved_before_the_draft_order_could_change_still_loads() {
        let old = r#"{"format":"Tournament","our_side":"Red","actions":[],"players":[],"series":null,"opponent":null}"#;
        let back = from_json(old, &champs()).unwrap();
        assert_eq!(
            (back.state.our_side, back.state.first),
            (Side::Red, Side::Blue)
        );
        assert_eq!(back.us, None, "nor could our team");
        assert_eq!(back.saved, None, "nor were games saved");
    }

    #[test]
    fn a_decided_series_comes_back_showing_its_last_game() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_series(3).unwrap();
        s.arrange(Side::Blue, false).unwrap();
        for _ in 0..2 {
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
        }
        assert!(s.series.as_ref().unwrap().is_over());
        assert_eq!(round_trip(&s), s);
    }

    #[test]
    fn a_scrim_comes_back_in_the_game_after_two_nil() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        for _ in 0..2 {
            finish_draft(&mut s, &c);
            s.next_game(Some(true)).unwrap();
        }
        s.apply(&c, "Zyra").unwrap();
        assert_eq!(s.state.actions.len(), 1);
        assert_eq!(round_trip(&s), s);
    }

    #[test]
    fn a_scrim_remembers_which_games_were_saved() {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.start_scrim(3).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true)).unwrap();
        s.block(|| "b1".into());
        s.mark_saved();
        finish_draft(&mut s, &c);
        s.next_game(None).unwrap();
        let back = round_trip(&s);
        assert_eq!(back.unsaved(), [2]);
        assert_eq!(back, s, "and the block goes on");
    }

    /// Save a draft with two bans, change the text, and load it.
    fn load_edited(edit: impl Fn(&str) -> String) -> Result<Sandbox, String> {
        let c = champs();
        let mut s = Sandbox::new(Side::Blue);
        s.apply(&c, "Jinx").unwrap();
        s.apply(&c, "Zyra").unwrap();
        from_json(&edit(&to_json(&s).unwrap()), &c)
    }

    #[test]
    fn text_that_is_not_a_draft_this_app_could_have_made_is_an_error() {
        assert!(load_edited(str::to_string).is_ok());
        assert!(load_edited(|_| "{broken".into()).is_err());
        let twice = load_edited(|t| t.replace("Zyra", "Jinx"));
        assert!(twice.is_err(), "Jinx banned twice: {twice:?}");
        let unknown = load_edited(|t| t.replace("Zyra", "Nobody"));
        assert!(unknown.is_err(), "{unknown:?}");
    }
}

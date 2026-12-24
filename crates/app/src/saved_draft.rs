//! The draft on disk, so a series being prepared survives closing the app.

use crate::files::{with_suffix, write_atomic};
use crate::opponent_view::TeamRef;
use crate::sandbox::Sandbox;
use champions::Champions;
use core_model::{DraftAction, Side};
use draft_engine::{is_skipped_ban, DraftState, Series};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// File name inside the app's config directory, next to the settings.
pub const DRAFT_FILE: &str = "draft.json";

/// What the file holds. The Fearless locks aren't stored: they follow from the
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

/// Write the sandbox to `path`, creating its folder.
pub fn save(path: &Path, sandbox: &Sandbox) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(&SavedDraft::of(sandbox)).map_err(|e| e.to_string())?;
    write_atomic(path, &json)
}

/// Read the sandbox saved at `path`, or `None` when nothing was saved.
pub fn load(path: &Path, champions: &Champions) -> Result<Option<Sandbox>, String> {
    let err = |e: String| format!("{}: {e}", path.display());
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(err(e.to_string())),
    };
    let saved: SavedDraft = serde_json::from_slice(&bytes).map_err(|e| err(e.to_string()))?;
    saved.restore(champions).map(Some).map_err(err)
}

/// The draft to start the app with: the saved one, else a new one. A file that
/// can't be used is renamed to `*.bad` rather than overwritten by the next edit.
pub fn load_or_default(path: &Path, champions: &Champions) -> Sandbox {
    load(path, champions)
        .unwrap_or_else(|e| {
            eprintln!("saved draft not restored: {e}");
            if let Err(e) = std::fs::rename(path, with_suffix(path, ".bad")) {
                eprintln!("could not keep {} aside: {e}", path.display());
            }
            None
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::sandbox::tests::finish_draft;
    use crate::test_support::temp_dir;

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    /// Save, then load what was saved.
    fn round_trip(name: &str, s: &Sandbox) -> Option<Sandbox> {
        let path = temp_dir(name).join("config").join(DRAFT_FILE);
        save(&path, s).unwrap();
        load(&path, &champs()).unwrap()
    }

    #[test]
    fn nothing_saved_yet_loads_nothing() {
        let path = temp_dir("saved-draft-none").join(DRAFT_FILE);
        assert_eq!(load(&path, &champs()), Ok(None));
    }

    #[test]
    fn a_single_draft_comes_back_with_its_skipped_ban() {
        let mut s = Sandbox::new(Side::Red);
        s.skip_ban().unwrap();
        s.apply(&champs(), "Jinx").unwrap();
        assert_eq!(round_trip("saved-draft-single", &s), Some(s));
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
        let back = round_trip("saved-draft-series", &s).unwrap();
        assert_eq!(back.state.locked.len(), 10);
        assert_eq!(back, s);
    }

    #[test]
    fn the_opponent_comes_back() {
        let mut s = Sandbox::new(Side::Blue);
        s.opponent = Some(TeamRef {
            id: "T1".into(),
            name: "Team One".into(),
        });
        assert_eq!(round_trip("saved-draft-opponent", &s), Some(s));
    }

    #[test]
    fn a_file_from_before_the_draft_order_could_change_still_loads() {
        let path = temp_dir("saved-draft-old").join(DRAFT_FILE);
        let old = r#"{"format":"Tournament","our_side":"Red","actions":[],"players":[],"series":null,"opponent":null}"#;
        std::fs::write(&path, old).unwrap();
        let back = load(&path, &champs()).unwrap().unwrap();
        assert_eq!(
            (back.state.our_side, back.state.first),
            (Side::Red, Side::Blue)
        );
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
        assert_eq!(round_trip("saved-draft-decided", &s), Some(s));
    }

    /// Save a one-ban draft, change the file's text, and load it.
    fn load_edited(name: &str, edit: impl Fn(&str) -> String) -> Result<Option<Sandbox>, String> {
        let c = champs();
        let path = temp_dir(name).join(DRAFT_FILE);
        let mut s = Sandbox::new(Side::Blue);
        s.apply(&c, "Jinx").unwrap();
        s.apply(&c, "Zyra").unwrap();
        save(&path, &s).unwrap();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        std::fs::write(&path, edit(&text)).unwrap();
        load(&path, &c)
    }

    #[test]
    fn a_file_that_is_not_a_saved_draft_is_an_error() {
        assert!(load_edited("saved-draft-broken", |_| "{broken".into()).is_err());
    }

    #[test]
    fn a_draft_that_breaks_the_rules_is_an_error() {
        let twice = load_edited("saved-draft-twice", |t| t.replace("Zyra", "Jinx"));
        assert!(twice.is_err(), "Jinx banned twice: {twice:?}");
    }

    #[test]
    fn a_champion_this_build_does_not_know_is_an_error() {
        let unknown = load_edited("saved-draft-unknown", |t| t.replace("Zyra", "Nobody"));
        assert!(unknown.is_err(), "{unknown:?}");
    }
}

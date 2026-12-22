//! The sandbox draft on disk, so a series being prepared survives closing the app.

use crate::engines::draft::{is_skipped_ban, DraftState, PlayerSlot, Series};
use crate::opponent_view::TeamRef;
use crate::sandbox::Sandbox;
use champions::Champions;
use core_model::{DraftAction, DraftFormat, Side};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// File name inside the app's config directory, next to the settings.
pub const DRAFT_FILE: &str = "draft.json";

/// What the file holds. The Fearless locks aren't stored: they follow from the
/// series' earlier games, so the two can't disagree.
#[derive(Serialize, Deserialize)]
struct SavedDraft {
    format: DraftFormat,
    our_side: Side,
    actions: Vec<DraftAction>,
    players: Vec<PlayerSlot>,
    series: Option<Series>,
    #[serde(default)]
    opponent: Option<TeamRef>,
}

impl SavedDraft {
    fn of(s: &Sandbox) -> Self {
        Self {
            format: s.state.format,
            our_side: s.state.our_side,
            actions: s.state.actions.clone(),
            players: s.state.our_players.clone(),
            series: s.series.clone(),
            opponent: s.opponent.clone(),
        }
    }

    /// Replays the draft through the usual rules, so an edited or outdated file
    /// is an error and never a draft the app couldn't have made.
    fn restore(self, champions: &Champions) -> Result<Sandbox, String> {
        let mut s = Sandbox::new(self.format, self.our_side);
        for p in self.players {
            let pool = p.pool.map(|ids| ids.into_iter().map(|c| c.0).collect());
            s.set_player(champions, p.pick_slot, p.role, pool)?;
        }
        let players = std::mem::take(&mut s.state.our_players);
        let state = match &self.series {
            // A decided series shows its last game, which the series holds itself.
            Some(series) if series.is_over() => series
                .clone()
                .reopen_last_game()
                .ok_or("a decided series without games")?,
            Some(series) => replay(series.next_game(self.our_side), self.actions, champions)?,
            None => replay(s.state, self.actions, champions)?,
        };
        Ok(Sandbox {
            state: state.with_players(players),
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
        draft.push(a).map_err(|e| e.to_string())?;
    }
    Ok(draft)
}

/// Write the sandbox to `path`, creating its folder. The file is replaced in one
/// step, so a crash can't leave half a draft.
pub fn save(path: &Path, sandbox: &Sandbox) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    let json = serde_json::to_vec_pretty(&SavedDraft::of(sandbox)).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let tmp = with_suffix(path, ".tmp");
    std::fs::write(&tmp, json).map_err(err)?;
    std::fs::rename(&tmp, path).map_err(err)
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

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::engines::draft::Fearless;
    use crate::sandbox::tests::finish_draft;
    use crate::test_support::temp_dir;
    use crate::vm::Role;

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
    fn a_single_draft_comes_back_with_its_players_and_pools() {
        let c = champs();
        let mut s = Sandbox::new(DraftFormat::RankedSolo, Side::Red);
        s.set_player(&c, 1, Role::Mid, Some(vec!["Ahri".into(), "Zed".into()]))
            .unwrap();
        s.set_player(&c, 2, Role::Support, None).unwrap();
        s.apply(&c, "Jinx", Some(Side::Red)).unwrap();
        assert_eq!(round_trip("saved-draft-single", &s), Some(s));
    }

    #[test]
    fn a_series_in_progress_comes_back_with_its_locks_and_score() {
        let c = champs();
        let mut s = Sandbox::new(DraftFormat::Tournament, Side::Blue);
        s.start_series(5, Fearless::Hard).unwrap();
        finish_draft(&mut s, &c);
        s.next_game(Some(true), Side::Red).unwrap();
        s.apply(&c, "Zyra", None).unwrap();
        let back = round_trip("saved-draft-series", &s).unwrap();
        assert_eq!(back.state.locked.len(), 10);
        assert_eq!(back, s);
    }

    #[test]
    fn the_opponent_comes_back_and_older_files_have_none() {
        let mut s = Sandbox::new(DraftFormat::Tournament, Side::Blue);
        s.opponent = Some(crate::opponent_view::TeamRef {
            id: "T1".into(),
            name: "Team One".into(),
        });
        assert_eq!(round_trip("saved-draft-opponent", &s), Some(s));
        // As written before opponents existed.
        let path = temp_dir("saved-draft-old").join(DRAFT_FILE);
        let old =
            r#"{"format":"Tournament","our_side":"Red","actions":[],"players":[],"series":null}"#;
        std::fs::write(&path, old).unwrap();
        let back = load(&path, &champs()).unwrap().unwrap();
        assert_eq!((back.opponent, back.state.our_side), (None, Side::Red));
    }

    #[test]
    fn a_decided_series_comes_back_showing_its_last_game() {
        let c = champs();
        let mut s = Sandbox::new(DraftFormat::Tournament, Side::Blue);
        s.start_series(3, Fearless::Hard).unwrap();
        for side in [Side::Red, Side::Blue] {
            finish_draft(&mut s, &c);
            s.next_game(Some(true), side).unwrap();
        }
        assert!(s.series.as_ref().unwrap().is_over());
        assert_eq!(round_trip("saved-draft-decided", &s), Some(s));
    }

    /// Save a one-ban draft, change the file's text, and load it.
    fn load_edited(name: &str, edit: impl Fn(&str) -> String) -> Result<Option<Sandbox>, String> {
        let c = champs();
        let path = temp_dir(name).join(DRAFT_FILE);
        let mut s = Sandbox::new(DraftFormat::Tournament, Side::Blue);
        s.apply(&c, "Jinx", None).unwrap();
        s.apply(&c, "Zyra", None).unwrap();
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

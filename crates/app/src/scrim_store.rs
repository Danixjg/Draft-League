//! The folder the team's scrims are kept in, one file per game (specs/14-scrims.md).
//! What it can't read it names, and never changes, moves or writes over.

use crate::files::write_atomic;
use scrims::{from_text, to_text, Scrim, ScrimError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where deleted games go, inside the folder, so that they can be taken back by hand.
const DELETED: &str = "deleted";
/// What a game that was deleted or moved away is answered with.
pub const GONE: &str = "This game is no longer there.";

pub struct ScrimStore {
    dir: PathBuf,
}

/// What the folder holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReadScrims {
    pub scrims: Vec<Scrim>,
    /// Files that aren't games this app can read, as "name: why".
    pub unreadable: Vec<String>,
}

/// The games' files as they are on disk, two copies of a game included.
#[derive(Default)]
struct Listing {
    games: Vec<(PathBuf, Scrim)>,
    unreadable: Vec<String>,
}

impl Listing {
    /// Each game once, by id: of two copies the last changed counts.
    fn counted(&self) -> BTreeMap<&str, (&Path, &Scrim)> {
        let changed = |s: &Scrim| s.log.last().map(|e| e.at.clone());
        let mut counted: BTreeMap<&str, (&Path, &Scrim)> = BTreeMap::new();
        for (path, scrim) in &self.games {
            let found = counted.get(scrim.id.as_str());
            if found.is_none_or(|(_, other)| changed(scrim) > changed(other)) {
                counted.insert(&scrim.id, (path, scrim));
            }
        }
        counted
    }
}

impl ScrimStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// In the order they were played ([`Scrim::age`]). A missing folder is empty. Of two files with one id, the
    /// last changed counts.
    pub fn read(&self) -> ReadScrims {
        let listing = match self.list() {
            Ok(listing) => listing,
            Err(e) => {
                return ReadScrims {
                    scrims: Vec::new(),
                    unreadable: vec![e],
                }
            }
        };
        let mut scrims: Vec<Scrim> = listing
            .counted()
            .into_values()
            .map(|(_, scrim)| scrim.clone())
            .collect();
        scrims.sort_by(|a, b| a.age().cmp(&b.age()));
        ReadScrims {
            scrims,
            unreadable: listing.unreadable,
        }
    }

    /// Write each game to its file. A game that is in the folder goes back into the file
    /// it was read from; a new one never goes over something that is there already.
    pub fn save(&self, scrims: &[Scrim]) -> Result<(), String> {
        let listing = self.list()?;
        let known = listing.counted();
        std::fs::create_dir_all(&self.dir).map_err(|e| at(&self.dir, &e))?;
        for scrim in scrims {
            let text = to_text(scrim).map_err(|e| e.to_string())?;
            let path = match known.get(scrim.id.as_str()) {
                Some((path, _)) => path.to_path_buf(),
                None => self.free_path(&scrim.file_name())?,
            };
            write_atomic(&path, text.as_bytes())?;
        }
        Ok(())
    }

    /// Move every file of the game to `deleted/`, never over another file.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let listing = self.list()?;
        let mut files = listing.games.iter().filter(|(_, s)| s.id == id).peekable();
        if files.peek().is_none() {
            return Err(GONE.into());
        }
        let deleted = self.dir.join(DELETED);
        std::fs::create_dir_all(&deleted).map_err(|e| at(&deleted, &e))?;
        for (path, _) in files {
            let Some(name) = path.file_name() else {
                continue;
            };
            let to = unused(&deleted.join(name))?;
            std::fs::rename(path, to).map_err(|e| at(path, &e))?;
        }
        Ok(())
    }

    /// Where a new game's file goes.
    fn free_path(&self, name: &str) -> Result<PathBuf, String> {
        let path = self.dir.join(name);
        if taken(&path)? {
            return Err(format!(
                "{}: something else is there already",
                path.display()
            ));
        }
        Ok(path)
    }

    /// Every game's file, in the order of their names. A missing folder has none.
    fn list(&self) -> Result<Listing, String> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Listing::default()),
            Err(e) => return Err(at(&self.dir, &e)),
        };
        let mut paths = entries
            .map(|entry| entry.map(|e| e.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| at(&self.dir, &e))?;
        paths.sort();
        let mut listing = Listing::default();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !is_game_file(&name) {
                continue;
            }
            match read_game(&path) {
                Ok(scrim) => listing.games.push((path, scrim)),
                Err(e) => listing.unreadable.push(format!("{name}: {e}")),
            }
        }
        Ok(listing)
    }
}

/// Whether the file is meant to be a game. A sync program puts its mark on a copy before
/// `.json`, so more than [`scrims::EXTENSION`] counts: a correction in a copy must not be lost.
fn is_game_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains(".scrim") && name.ends_with(".json")
}

fn read_game(path: &Path) -> Result<Scrim, ScrimError> {
    let text = std::fs::read_to_string(path).map_err(|e| ScrimError::Unreadable(e.to_string()))?;
    from_text(&text)
}

/// Whether a file or a folder is at `path`.
fn taken(path: &Path) -> Result<bool, String> {
    path.try_exists().map_err(|e| at(path, &e))
}

/// `path`, or if that is taken the first of `name.2.scrim.json`, `name.3.scrim.json`, …
/// that isn't. The number comes before `.scrim`, so that a file moved back is read again.
fn unused(path: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let split = name
        .to_ascii_lowercase()
        .rfind(".scrim")
        .unwrap_or(name.len());
    let (stem, rest) = name.split_at(split);
    let mut next = path.to_path_buf();
    let mut number = 1u32;
    while taken(&next)? {
        number += 1;
        next = path.with_file_name(format!("{stem}.{number}{rest}"));
    }
    Ok(next)
}

fn at(path: &Path, e: &std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;
    use core_model::{ChampionId, Side};
    use draft_engine::{DraftState, ROLES};
    use scrims::{Entry, Played, Taken, FORMAT};

    /// A whole game with invented champions.
    fn scrim(date: &str, block: &str, game: u8) -> Scrim {
        let mut state = DraftState::new(Side::Blue);
        let mut draft = Vec::new();
        while let Some(turn) = state.next_turn() {
            let champion = ChampionId(format!("Champion{}", draft.len()));
            state.apply(turn.side, turn.kind, champion.clone()).unwrap();
            draft.push(Taken {
                side: turn.side,
                kind: turn.kind,
                champion: Some(champion),
            });
        }
        let mut picks = Vec::new();
        for side in [Side::Blue, Side::Red] {
            for (champion, role) in state.picks(side).into_iter().zip(ROLES) {
                picks.push(Played {
                    side,
                    role,
                    champion: champion.clone(),
                    player: (side == Side::Blue).then(|| format!("Player {role:?}")),
                });
            }
        }
        Scrim {
            format: scrims::format_of(None),
            id: scrims::id(block, game),
            block: block.into(),
            game,
            date: date.into(),
            patch: None,
            us: "Our team".into(),
            them: "Other team".into(),
            our_side: Side::Blue,
            draft,
            picks,
            we_won: Some(true),
            decided_by: None,
            note: String::new(),
            log: vec![Entry {
                by: "Coach A".into(),
                at: "2026-12-29T18:00:00.000Z".into(),
            }],
        }
    }

    fn store(name: &str) -> ScrimStore {
        ScrimStore::new(temp_dir(name).join("scrims"))
    }

    /// The names of the files in `dir`, in order.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn games_come_back_in_playing_order() {
        let store = store("scrims-order");
        assert_eq!(store.read(), ReadScrims::default(), "no folder yet");
        let mut evening = scrim("2026-12-29", "b1", 1);
        evening.log[0].at = "2026-12-29T21:00:00.000Z".into();
        let games = [
            scrim("2026-12-29", "b2", 2),
            scrim("2026-12-29", "b2", 1),
            scrim("2026-12-28", "b3", 1),
            evening,
        ];
        store.save(&games).unwrap();
        let read = store.read();
        let ids: Vec<_> = read.scrims.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["b3-1", "b2-1", "b2-2", "b1-1"]);
        assert_eq!(read.scrims[2], games[0]);
        assert!(read.unreadable.is_empty());
    }

    #[test]
    fn a_game_keeps_its_file_when_its_date_is_corrected() {
        let store = store("scrims-redate");
        let mut game = scrim("2026-12-29", "b1", 1);
        store.save(std::slice::from_ref(&game)).unwrap();
        game.date = "2026-12-28".into();
        store.save(std::slice::from_ref(&game)).unwrap();
        assert_eq!(names(store.dir()), ["2026-12-29-b1-1.scrim.json"]);
        assert_eq!(store.read().scrims, [game]);
    }

    #[test]
    fn a_broken_and_a_newer_file_are_named_and_left_alone() {
        let store = store("scrims-broken");
        store.save(&[scrim("2026-12-29", "b1", 1)]).unwrap();
        let put = |name: &str, text: &str| std::fs::write(store.dir().join(name), text).unwrap();
        put("a.scrim.json", "{broken");
        let newer = format!(r#"{{"format": {}}}"#, FORMAT + 1);
        put("b.scrim.json", &newer);
        put("notes.txt", "not a game");
        let read = store.read();
        assert_eq!(read.scrims.len(), 1);
        assert_eq!(read.unreadable.len(), 2, "{:?}", read.unreadable);
        assert!(read.unreadable[0].starts_with("a.scrim.json: it can't be read ("));
        assert_eq!(
            read.unreadable[1],
            "b.scrim.json: it was saved by a newer version of this app"
        );
        let text = |name: &str| std::fs::read_to_string(store.dir().join(name)).unwrap();
        assert_eq!(text("a.scrim.json"), "{broken");
        assert_eq!(text("b.scrim.json"), newer);
    }

    #[test]
    fn two_copies_of_a_game_count_once() {
        let store = store("scrims-copies");
        let game = scrim("2026-12-29", "b1", 1);
        store.save(std::slice::from_ref(&game)).unwrap();
        let mut later = game.clone();
        later.note = "Corrected.".into();
        later.log.push(Entry {
            by: "Analyst B".into(),
            at: "2026-12-30T09:00:00.000Z".into(),
        });
        let copy = store.dir().join("x.scrim.json");
        std::fs::write(&copy, scrims::to_text(&later).unwrap()).unwrap();
        assert_eq!(store.read().scrims, std::slice::from_ref(&later));
        assert_eq!(names(store.dir()).len(), 2);

        // Saving goes into the copy that counts.
        later.note = "Again.".into();
        store.save(std::slice::from_ref(&later)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&copy).unwrap(),
            scrims::to_text(&later).unwrap()
        );

        store.delete(&game.id).unwrap();
        assert!(store.read().scrims.is_empty());
        assert_eq!(names(&store.dir().join("deleted")).len(), 2);
    }

    #[test]
    fn the_copies_a_sync_program_makes_are_read_too() {
        let marks = [
            "2026-12-29-b1-1.scrim (1).json",
            "2026-12-29-b1-2.scrim-LAPTOP.json",
            "2026-12-29-b1-3.scrim (Coach A's conflicted copy 2026-12-30).json",
            "2026-12-29-b1-4.Scrim - Copy.JSON",
        ];
        let store = store("scrims-marks");
        std::fs::create_dir_all(store.dir()).unwrap();
        for (name, number) in marks.iter().zip(1u8..) {
            let text = scrims::to_text(&scrim("2026-12-29", "b1", number)).unwrap();
            std::fs::write(store.dir().join(name), text).unwrap();
        }
        for name in [
            "2026-12-29-b1-2.scrim.json.tmp",
            "notes.txt",
            "settings.json",
        ] {
            std::fs::write(store.dir().join(name), "not a game").unwrap();
        }
        let read = store.read();
        let games: Vec<_> = read.scrims.iter().map(|s| s.game).collect();
        assert_eq!(games, [1, 2, 3, 4], "{:?}", read.unreadable);
        assert!(read.unreadable.is_empty(), "{:?}", read.unreadable);
    }

    #[test]
    fn a_deleted_game_can_be_taken_back_by_hand() {
        let store = store("scrims-delete");
        let game = scrim("2026-12-29", "b1", 1);
        let name = "2026-12-29-b1-1.scrim.json";
        let gone = store.dir().join("deleted");
        store.save(std::slice::from_ref(&game)).unwrap();
        let bytes = std::fs::read(store.dir().join(name)).unwrap();
        store.delete(&game.id).unwrap();
        assert_eq!(store.read(), ReadScrims::default());
        assert_eq!(std::fs::read(gone.join(name)).unwrap(), bytes);

        store.save(std::slice::from_ref(&game)).unwrap();
        store.delete(&game.id).unwrap();
        let second = "2026-12-29-b1-1.2.scrim.json";
        assert_eq!(names(&gone), [second, name]);
        std::fs::rename(gone.join(second), store.dir().join(second)).unwrap();
        assert_eq!(store.read().scrims, std::slice::from_ref(&game));
        assert_eq!(
            store.delete("unknown-1"),
            Err("This game is no longer there.".into())
        );
    }

    #[test]
    fn a_file_the_store_cant_read_is_never_written_over() {
        let store = store("scrims-taken");
        std::fs::create_dir_all(store.dir()).unwrap();
        let path = store.dir().join("2026-12-29-b1-1.scrim.json");
        std::fs::write(&path, "{broken").unwrap();
        let e = store.save(&[scrim("2026-12-29", "b1", 1)]).unwrap_err();
        assert!(e.contains("2026-12-29-b1-1.scrim.json"), "{e}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{broken");
    }

    #[test]
    fn a_folder_that_cant_be_listed_is_named() {
        let store = store("scrims-unlistable");
        std::fs::write(store.dir(), "in the way").unwrap();
        let read = store.read();
        assert!(read.scrims.is_empty());
        let why = &read.unreadable;
        assert!(
            why.len() == 1 && why[0].starts_with(&format!("{}: ", store.dir().display())),
            "{why:?}"
        );
        assert!(store.save(&[scrim("2026-12-29", "b1", 1)]).is_err());
        assert!(store.delete("b1-1").is_err());
    }
}

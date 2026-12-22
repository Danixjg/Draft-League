//! The pro games as Scout and the opponent panel use them, kept on disk so only the
//! first start reads every feed. Derived from the match data: it lives in the cache
//! folder, which is never committed.

use crate::files::write_atomic;
use crate::scout::ScoutGame;
use core_model::split::fnv1a64;
use std::path::{Path, PathBuf};

/// The file, relative to the cache directory.
pub const GAMES_CACHE_FILE: &str = "games/scout.bin";

/// Where the games are kept, and what they were made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamesCache {
    path: PathBuf,
    key: String,
}

impl GamesCache {
    /// The cache for the match data at `data_dir`, read by the program `build`.
    pub fn new(cache_dir: &Path, data_dir: &Path, build: &str) -> Self {
        let mut files: Vec<String> = std::fs::read_dir(data_dir.join("lol"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| format!("{:?} {}", f.file_name(), stamp(&f.path())))
            .collect();
        files.sort_unstable();
        let made_from = format!("{build}\n{}", files.join("\n"));
        Self {
            path: cache_dir.join(GAMES_CACHE_FILE),
            key: format!("{:016x}", fnv1a64(made_from.as_bytes())),
        }
    }

    /// The saved games, if they were made from the same data by the same build.
    pub fn load(&self) -> Option<Vec<ScoutGame>> {
        let bytes = std::fs::read(&self.path).ok()?;
        let config = bincode::config::standard();
        let (key, read): (String, usize) =
            bincode::serde::decode_from_slice(&bytes, config).ok()?;
        if key != self.key {
            return None;
        }
        let (games, _) = bincode::serde::decode_from_slice(bytes.get(read..)?, config).ok()?;
        Some(games)
    }

    pub fn save(&self, games: &[ScoutGame]) -> Result<(), String> {
        let config = bincode::config::standard();
        let mut bytes =
            bincode::serde::encode_to_vec(&self.key, config).map_err(|e| e.to_string())?;
        bytes.extend(bincode::serde::encode_to_vec(games, config).map_err(|e| e.to_string())?);
        write_atomic(&self.path, &bytes)
    }
}

/// This program: its version and its file, so a rebuilt app never trusts games an
/// older set of rules worked out.
pub fn this_build() -> String {
    let exe = std::env::current_exe().map_or_else(|_| String::new(), |p| stamp(&p));
    format!("{} {exe}", env!("CARGO_PKG_VERSION"))
}

/// Size and modification time of a file.
fn stamp(path: &Path) -> String {
    std::fs::metadata(path).map_or_else(
        |_| "missing".into(),
        |m| format!("{} {:?}", m.len(), m.modified().ok()),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::scout::tests::game;
    use crate::scout::ObjectiveKind;
    use crate::scout_macro::{GameMacro, GankLane, JungleStart};
    use crate::test_support::temp_dir;
    use crate::vm::Side;

    /// A data folder with two feeds (contents don't matter here).
    fn data(name: &str) -> (PathBuf, PathBuf) {
        let root = temp_dir(name);
        let data = root.join("data");
        std::fs::create_dir_all(data.join("lol")).unwrap();
        for f in ["series.csv", "events_1.zst", "events_2.zst"] {
            std::fs::write(data.join("lol").join(f), "x").unwrap();
        }
        (root.join("cache"), data)
    }

    fn games() -> Vec<ScoutGame> {
        let mut g = game(1, "LCS", "2026-01-10", "C9", "TL", Side::Blue);
        g.firsts = Some(vec![(ObjectiveKind::Dragon, 312, Side::Red)]);
        let habits = GameMacro {
            jungle_start: Some(JungleStart::BotSide),
            first_gank: Some((190, GankLane::Mid)),
            ..GameMacro::default()
        };
        g.macros = Some([habits, GameMacro::default()]);
        vec![g, game(2, "LCS", "2026-01-11", "C9", "TL", Side::Red)]
    }

    #[test]
    fn saved_games_come_back_whole() {
        let (cache, data) = data("games-cache-round-trip");
        let c = GamesCache::new(&cache, &data, "1");
        assert_eq!(c.load(), None, "nothing saved yet");
        c.save(&games()).unwrap();
        assert_eq!(GamesCache::new(&cache, &data, "1").load(), Some(games()));
    }

    #[test]
    fn new_match_data_is_read_again() {
        let (cache, data) = data("games-cache-new-data");
        GamesCache::new(&cache, &data, "1").save(&games()).unwrap();
        let feed = data.join("lol").join("events_2.zst");
        std::fs::write(&feed, "longer").unwrap();
        assert_eq!(GamesCache::new(&cache, &data, "1").load(), None, "changed");
        GamesCache::new(&cache, &data, "1").save(&games()).unwrap();
        std::fs::write(data.join("lol").join("events_3.zst"), "x").unwrap();
        assert_eq!(GamesCache::new(&cache, &data, "1").load(), None, "added");
        GamesCache::new(&cache, &data, "1").save(&games()).unwrap();
        std::fs::remove_file(&feed).unwrap();
        assert_eq!(GamesCache::new(&cache, &data, "1").load(), None, "removed");
    }

    #[test]
    fn another_build_reads_the_data_again() {
        let (cache, data) = data("games-cache-build");
        GamesCache::new(&cache, &data, "1").save(&games()).unwrap();
        assert_eq!(GamesCache::new(&cache, &data, "2").load(), None);
    }

    #[test]
    fn a_damaged_file_is_ignored() {
        let (cache, data) = data("games-cache-damaged");
        let c = GamesCache::new(&cache, &data, "1");
        c.save(&games()).unwrap();
        let path = cache.join(GAMES_CACHE_FILE);
        let bytes = std::fs::read(&path).unwrap_or_default();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        assert_eq!(c.load(), None);
        std::fs::write(&path, "not a cache").unwrap();
        assert_eq!(c.load(), None);
    }
}

//! The web version (specs/12-web.md): a folder ready for Vercel, with the page in
//! [`PAGE`] and a lock in front of it that needs a password.

use draft_engine::{OutputPaths, DRAFT_METRICS_FILE};
use std::path::Path;
use views::load::load_games;
use web::SiteData;

/// Where it is made, in the ignored build folder: it holds match data.
pub const FOLDER: &str = "target/web";

/// The page itself, in [`FOLDER`]: files any web server can serve.
pub const PAGE: &str = "public";

/// What puts the page behind a password on Vercel.
const LOCK: [(&str, &str); 2] = [
    (
        "middleware.js",
        include_str!("../../../ui/hosting/middleware.js"),
    ),
    (
        "vercel.json",
        include_str!("../../../ui/hosting/vercel.json"),
    ),
];

/// The names the page asks for (`ui/src/web/backend.ts`).
const PROGRAM: &str = "breaking-league.wasm";
const DATA: &str = "breaking-league.data";

pub const BEFORE_PUBLISHING: &str = "\
It contains records of the licensed matches. The data licence allows showing the project
to the judges and organisers, not publishing the data. The folder is ready for Vercel
behind a password: see \"Publishing it\" in specs/12-web.md.";

/// Complete the built page in `site`: the program it runs, what that shows, and the lock.
pub fn add_program_and_data(
    site: &Path,
    program: &Path,
    data: &Path,
    cache: &Path,
) -> Result<(), String> {
    let site_data = collect(data, cache)?;
    println!("{} games.", site_data.games.len());
    let write = |name: &str, bytes: &[u8]| {
        let path = site.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    // The lock first: the folder never holds match data without it.
    for (name, text) in LOCK {
        write(name, text.as_bytes())?;
    }
    write(&format!("{PAGE}/{PROGRAM}"), &read(program)?)?;
    write(&format!("{PAGE}/{DATA}"), &site_data.to_bytes()?)
}

fn collect(data: &Path, cache: &Path) -> Result<SiteData, String> {
    let (games, unreadable) = load_games(data)?;
    if let Some(first) = unreadable.first() {
        return Err(format!(
            "{} matches could not be read, the first: {first}",
            unreadable.len()
        ));
    }
    if games.is_empty() {
        return Err("there are no games in the match data".into());
    }
    Ok(SiteData {
        model: read(&OutputPaths::under(cache).model)?,
        // Only shown: a model without its results is still a model.
        metrics: read(&cache.join(DRAFT_METRICS_FILE)).unwrap_or_default(),
        games,
    })
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[test]
    fn the_page_asks_for_the_files_setup_writes() {
        let page = include_str!("../../../ui/src/web/backend.ts");
        for name in [PROGRAM, DATA] {
            assert!(page.contains(&format!("'{name}'")), "{name}");
        }
    }

    #[test]
    fn it_is_made_where_the_page_is_built_which_git_ignores() {
        let scripts = include_str!("../../../ui/package.json");
        for script in ["build:web", "preview:web"] {
            let line = scripts.lines().find(|l| l.contains(script)).unwrap();
            let folder = format!("--outDir ../{FOLDER}/{PAGE}\"");
            assert!(line.contains(&folder), "{line}");
        }
        let ignored = include_str!("../../../.gitignore");
        let (top, _) = FOLDER.split_once('/').unwrap();
        assert!(ignored.lines().any(|l| l == format!("{top}/")));
    }

    #[test]
    fn vercel_serves_only_the_page_and_never_without_the_lock() {
        let [(lock, _), (settings, text)] = LOCK;
        assert_eq!((lock, settings), ("middleware.js", "vercel.json"));
        assert!(text.contains(&format!("\"outputDirectory\": \"{PAGE}\"")));
        // A list of paths could leave one out.
        assert!(!text.contains("matcher") && !LOCK[0].1.contains("matcher"));
    }

    #[test]
    fn without_games_nothing_is_written() {
        let data = temp_dir("website-no-games");
        std::fs::create_dir_all(data.join("lol")).unwrap();
        let header = "series_id,event,stage,scheduled_start,teams,file\n";
        std::fs::write(data.join("lol").join("series.csv"), header).unwrap();
        let site = temp_dir("website-site");
        let e = add_program_and_data(&site, Path::new("none"), &data, &site).unwrap_err();
        assert!(e.contains("no games"), "{e}");
        assert_eq!(std::fs::read_dir(&site).unwrap().count(), 0);
    }
}

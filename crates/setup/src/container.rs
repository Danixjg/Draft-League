//! The web version in a container (`compose.yaml`, specs/12-web.md). The image holds the
//! page and its program. The match data stays on the computer: it is read when the
//! container starts, and what the page shows is made from it there.

use crate::data::{self, Data};
use crate::{models, website};
use std::path::Path;

/// Write the page's data file in `site`, from the matches in `data`. The model under
/// `cache` is trained first if it isn't there yet.
pub fn prepare(data: &Path, cache: &Path, site: &Path) -> Result<(), String> {
    let problem = match data::look(data) {
        Data::Ready { matches } => {
            println!("{matches} matches.");
            models::ensure(data, cache, false)?;
            return website::add_data(site, data, cache);
        }
        Data::Absent => "it is empty".into(),
        Data::Incomplete(why) => why,
    };
    Err(format!(
        "the match data folder isn't usable: {problem}. On your computer, set STL_DATA_DIR \
         to the folder with Cloud9's match data. AGENTS.md says how to get it"
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    fn stops(name: &str, data: &Path) -> String {
        let (cache, site) = (
            temp_dir(&format!("{name}-cache")),
            temp_dir(&format!("{name}-site")),
        );
        let why = prepare(data, &cache, &site).unwrap_err();
        for dir in [cache, site] {
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{dir:?}");
        }
        why
    }

    #[test]
    fn without_match_data_it_says_how_to_give_it_some() {
        let why = stops("container-absent", &temp_dir("container-nothing"));
        assert!(why.contains("STL_DATA_DIR"), "{why}");
    }

    #[test]
    fn match_data_with_files_missing_is_refused() {
        let data = temp_dir("container-incomplete");
        std::fs::create_dir_all(data.join("lol")).unwrap();
        let index = "series_id,event,stage,scheduled_start,teams,file\n\
             1,Cup,Final,2026-01-01T00:00:00Z,A vs B,lol/events_1_grid.jsonl.zst\n";
        std::fs::write(data.join("lol/series.csv"), index).unwrap();
        let why = stops("container-missing", &data);
        assert!(why.contains("1 of 1"), "{why}");
    }

    /// The rules of a file that ignores paths, without its comments.
    fn rules(text: &str) -> Vec<&str> {
        let lines = text.lines().map(str::trim);
        lines
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    }

    #[test]
    fn the_image_is_built_from_the_sources_alone() {
        let rules = rules(include_str!("../../../.dockerignore"));
        // Nothing goes in unless it is named.
        let named = [
            "*",
            "!Cargo.toml",
            "!Cargo.lock",
            "!crates",
            "!docker",
            "!ui",
        ];
        let (first, refused) = rules.split_at(named.len());
        assert_eq!(first, named);
        assert!(refused.iter().all(|r| !r.starts_with('!')), "{refused:?}");
        // Among the sources, what git ignores stays out too.
        let ignored = self::rules(include_str!("../../../.gitignore"));
        for file in ignored.iter().filter(|r| r.starts_with("*.")) {
            assert!(refused.contains(&format!("**/{file}").as_str()), "{file}");
        }
        for folder in ["**/target", "**/.cache", "**/node_modules"] {
            assert!(refused.contains(&folder), "{folder}");
        }
    }

    #[test]
    fn only_this_computer_can_open_the_page_and_the_match_data_is_only_read() {
        let compose = include_str!("../../../compose.yaml");
        let after = |key: &str| compose.split_once(key).expect(key).1;
        let port = after("ports:").lines().nth(1).unwrap();
        assert!(port.contains("\"127.0.0.1:"), "{port}");
        let data = after("target: /data").lines().nth(1).unwrap();
        assert_eq!(data.trim(), "read_only: true");
    }
}

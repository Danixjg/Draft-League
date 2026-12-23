//! The match data: Cloud9's repository, cloned next to this one, League files only.
//! It is licensed for the hackathon and never enters this repository.

use crate::tools::run;
use grid_adapter::SeriesIndex;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DATA_REPO: &str = "https://github.com/cloud9esports/stl-hackathon-2026-grid-starter.git";

pub const DATA_LICENSE: &str =
    "https://github.com/cloud9esports/stl-hackathon-2026-grid-starter/blob/HEAD/LICENSE.md";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    Ready {
        matches: usize,
    },
    /// Nothing there yet.
    Absent,
    /// Something is there, but not all of it; says what is wrong.
    Incomplete(String),
}

/// Where the match data belongs: `STL_DATA_DIR` (passed in as `env`) if set, else next
/// to this repository at `root`, where the app looks for it.
pub fn location(env: Option<&OsStr>, root: &Path) -> PathBuf {
    match env.filter(|v| !v.is_empty()) {
        Some(_) => champions::stl_data_dir(env, root),
        None => root.with_file_name("stl-hackathon-2026-grid-starter"),
    }
}

/// What is at `dir`.
pub fn look(dir: &Path) -> Data {
    let empty = std::fs::read_dir(dir).map_or(true, |mut files| files.next().is_none());
    if empty {
        return Data::Absent;
    }
    let index = match SeriesIndex::load(dir) {
        Ok(index) if !index.entries.is_empty() => index,
        Ok(_) => return Data::Incomplete("lol/series.csv lists no matches".into()),
        Err(e) => return Data::Incomplete(e.to_string()),
    };
    let of = index.entries.len();
    let missing = index
        .entries
        .iter()
        .filter(|e| !e.path(dir).is_file())
        .count();
    if missing > 0 {
        return Data::Incomplete(format!("{missing} of {of} match files are missing"));
    }
    Data::Ready { matches: of }
}

/// Clone the League files of `repo` to `dir`, or finish a clone that was cut short.
pub fn download(repo: &str, dir: &Path) -> Result<(), String> {
    if look(dir) == Data::Absent {
        run(Command::new("git")
            .args([
                "clone",
                "--depth",
                "1",
                "--filter=blob:none",
                "--sparse",
                repo,
            ])
            .arg(dir))?;
    } else if !dir.join(".git").exists() {
        // Git would look for a repository in the folders above and change that one.
        return Err(format!(
            "{} isn't a copy of Cloud9's data. Move it away, or set STL_DATA_DIR to the data",
            dir.display()
        ));
    }
    let git = |args: &[&str]| run(Command::new("git").arg("-C").arg(dir).args(args));
    git(&["sparse-checkout", "set", "lol", "meta"])?;
    // Brings back files that are gone since.
    git(&["checkout", "--quiet", "HEAD", "--", "lol", "meta"])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    fn git(dir: &Path, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(who)
            .args(args)
            .output()
            .unwrap();
        assert!(ok.status.success(), "{args:?}: {ok:?}");
    }

    /// A repository shaped like Cloud9's, with invented files.
    fn repo(name: &str) -> (PathBuf, PathBuf) {
        let root = temp_dir(name);
        let repo = root.join("origin");
        for d in ["lol", "meta", "val"] {
            std::fs::create_dir_all(repo.join(d)).unwrap();
        }
        let index = "series_id,event,stage,scheduled_start,teams,file\n\
             1,Cup,Final,2026-01-01T00:00:00Z,A vs B,lol/events_1_grid.jsonl.zst\n\
             2,Cup,Final,2026-01-02T00:00:00Z,A vs B,lol/events_2_grid.jsonl.zst\n";
        std::fs::write(repo.join("lol/series.csv"), index).unwrap();
        for f in ["lol/events_1_grid.jsonl.zst", "lol/events_2_grid.jsonl.zst"] {
            std::fs::write(repo.join(f), f).unwrap();
        }
        std::fs::write(repo.join("meta/teams.csv"), "x").unwrap();
        std::fs::write(repo.join("val/big.zst"), "not needed").unwrap();
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "data"]);
        (repo, root.join("clone"))
    }

    #[test]
    fn the_data_belongs_next_to_the_repository_unless_the_environment_says_otherwise() {
        let root = Path::new("work").join("Draft-League");
        let next_to_it = Path::new("work").join("stl-hackathon-2026-grid-starter");
        assert_eq!(location(None, &root), next_to_it);
        assert_eq!(location(Some(OsStr::new("")), &root), next_to_it);
        let set = std::env::temp_dir().join("elsewhere");
        assert_eq!(location(Some(set.as_os_str()), &root), set);
    }

    #[test]
    fn an_empty_or_missing_folder_has_no_data_yet() {
        let dir = temp_dir("data-absent");
        assert_eq!(look(&dir), Data::Absent);
        assert_eq!(look(&dir.join("nowhere")), Data::Absent);
    }

    #[test]
    fn a_download_gets_the_league_files_and_leaves_the_rest() {
        let (repo, clone) = repo("data-download");
        download(repo.to_str().unwrap(), &clone).unwrap();
        assert_eq!(look(&clone), Data::Ready { matches: 2 });
        assert!(clone.join("meta/teams.csv").is_file());
        assert!(!clone.join("val").exists(), "VALORANT isn't used");
    }

    #[test]
    fn missing_match_files_are_counted_and_a_second_download_brings_them_back() {
        let (repo, clone) = repo("data-repair");
        download(repo.to_str().unwrap(), &clone).unwrap();
        std::fs::remove_file(clone.join("lol/events_2_grid.jsonl.zst")).unwrap();
        let Data::Incomplete(why) = look(&clone) else {
            panic!("a file is missing");
        };
        assert!(why.contains("1 of 2"), "{why}");
        download(repo.to_str().unwrap(), &clone).unwrap();
        assert_eq!(look(&clone), Data::Ready { matches: 2 });
    }

    #[test]
    fn a_clone_cut_short_before_the_files_came_is_finished() {
        let (repo, clone) = repo("data-cut-short");
        // Only the top level: cloned, but the League folders weren't chosen yet.
        let from = repo.to_str().unwrap();
        let to = clone.to_str().unwrap();
        git(&repo, &["clone", "-q", "--sparse", from, to]);
        assert!(matches!(look(&clone), Data::Incomplete(_)));
        download(from, &clone).unwrap();
        assert_eq!(look(&clone), Data::Ready { matches: 2 });
    }

    #[test]
    fn a_folder_with_something_else_in_it_is_left_alone() {
        let (repo, clone) = repo("data-other");
        std::fs::create_dir_all(&clone).unwrap();
        std::fs::write(clone.join("notes.txt"), "mine").unwrap();
        assert!(matches!(look(&clone), Data::Incomplete(_)));
        let e = download(repo.to_str().unwrap(), &clone).unwrap_err();
        assert!(e.contains(clone.to_str().unwrap()), "{e}");
        assert_eq!(
            std::fs::read_to_string(clone.join("notes.txt")).unwrap(),
            "mine"
        );
        assert!(!clone.join("lol").exists());
    }
}

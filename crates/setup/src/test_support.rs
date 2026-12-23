//! Helpers shared by unit tests.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

/// A fresh, empty directory in the system temp dir.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("breaking-league-setup-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

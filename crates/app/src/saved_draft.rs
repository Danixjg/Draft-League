//! The draft on disk, so a series being prepared survives closing the app.

use crate::files::{with_suffix, write_atomic};
use champions::Champions;
use std::path::Path;
use views::sandbox::Sandbox;
use views::saved_draft::{from_json, to_json};

/// File name inside the app's config directory, next to the settings.
pub const DRAFT_FILE: &str = "draft.json";

/// Write the sandbox to `path`, creating its folder.
pub fn save(path: &Path, sandbox: &Sandbox) -> Result<(), String> {
    write_atomic(path, to_json(sandbox)?.as_bytes())
}

/// Read the sandbox saved at `path`, or `None` when nothing was saved.
pub fn load(path: &Path, champions: &Champions) -> Result<Option<Sandbox>, String> {
    let err = |e: String| format!("{}: {e}", path.display());
    let json = match std::fs::read_to_string(path) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(err(e.to_string())),
    };
    from_json(&json, champions).map(Some).map_err(err)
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
    use crate::test_support::temp_dir;
    use core_model::Side;

    #[test]
    fn a_draft_is_saved_in_a_new_folder_and_read_back() {
        let champions = Champions::load_bundled().unwrap();
        let path = temp_dir("saved-draft").join("config").join(DRAFT_FILE);
        assert_eq!(load(&path, &champions), Ok(None), "nothing saved yet");
        let mut s = Sandbox::new(Side::Red);
        s.apply(&champions, "Jinx").unwrap();
        save(&path, &s).unwrap();
        assert_eq!(load(&path, &champions), Ok(Some(s)));
        std::fs::write(&path, "{broken").unwrap();
        let e = load(&path, &champions).unwrap_err();
        assert!(e.contains(DRAFT_FILE), "{e}");
    }
}

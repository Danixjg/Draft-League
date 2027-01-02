//! The sprite sheets in the cache folder.

use champions::{png_size, Champions};
use std::io::Read;
use std::path::Path;
use views::icons::{IconSheets, SheetInfo};

/// Size of a cached sheet from its PNG header; `None` if it's missing, corrupt
/// or truncated (then it's downloaded again).
fn cached_png_size(path: &Path) -> Option<(u32, u32)> {
    if !crate::ddragon::cached_png_ok(path) {
        return None;
    }
    let mut header = [0u8; 24];
    let mut file = std::fs::File::open(path).ok()?;
    file.read_exact(&mut header).ok()?;
    png_size(&header)
}

pub fn icon_sheets(base: &Champions, cache_dir: &Path) -> IconSheets {
    let mut sheets = Vec::new();
    let mut missing = Vec::new();
    for (sheet, path) in base.sprite_sheets(cache_dir) {
        match cached_png_size(&path) {
            Some((width, height)) => sheets.push(SheetInfo {
                sheet,
                path: path.to_string_lossy().into_owned(),
                width,
                height,
            }),
            None => missing.push(sheet),
        }
    }
    IconSheets {
        version: base.version().to_string(),
        sheets,
        missing,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::{fake_png, temp_dir as temp_cache};

    fn base() -> Champions {
        Champions::load_bundled().unwrap()
    }

    #[test]
    fn sheets_report_cached_sizes_and_missing_files() {
        let b = base();
        let cache = temp_cache("sheets");
        let all = b.sprite_sheets(&cache);
        // Cache only the first sheet.
        let (first, path) = &all[0];
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, fake_png(480, 144)).unwrap();

        let s = icon_sheets(&b, &cache);
        assert_eq!(s.sheets.len(), 1);
        assert_eq!(&s.sheets[0].sheet, first);
        assert_eq!((s.sheets[0].width, s.sheets[0].height), (480, 144));
        assert!(Path::new(&s.sheets[0].path).is_absolute());
        assert_eq!(s.missing.len(), all.len() - 1);
        assert!(!s.missing.contains(first));
    }

    #[test]
    fn a_truncated_sheet_counts_as_missing() {
        let b = base();
        let cache = temp_cache("truncated");
        let all = b.sprite_sheets(&cache);
        let (_, path) = &all[0];
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"\x89PNG").unwrap();
        assert_eq!(icon_sheets(&b, &cache).missing.len(), all.len());
    }
}

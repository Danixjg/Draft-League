//! Icon view models: where every champion icon sits on the Data Dragon sprite sheets,
//! and where the sheets themselves are.
//!
//! The frontend loads both once per session (`icon_index`, `icon_sheets`) and the
//! `<Icon>` component turns them into CSS (`ui/src/lib/icon.ts`).

use champions::{Champions, SpriteRef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A 48×48 icon's place on a sprite sheet (mirror of `champions::SpriteRef`).
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub sheet: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl From<&SpriteRef> for Sprite {
    fn from(s: &SpriteRef) -> Self {
        Self {
            sheet: s.sheet.clone(),
            x: s.x,
            y: s.y,
            w: s.w,
            h: s.h,
        }
    }
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq)]
pub struct IconEntry {
    /// Display name, used for `aria-label` and the initials fallback.
    pub name: String,
    pub sprite: Sprite,
}

/// Every champion the UI can draw, by Data Dragon id ("MonkeyKing").
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq)]
pub struct IconIndex {
    pub version: String,
    pub champions: BTreeMap<String, IconEntry>,
}

pub fn icon_index(base: &Champions) -> IconIndex {
    IconIndex {
        version: base.version().to_string(),
        champions: base
            .all()
            .map(|c| {
                (
                    c.id.0.clone(),
                    IconEntry {
                        name: c.name.clone(),
                        sprite: (&c.icon).into(),
                    },
                )
            })
            .collect(),
    }
}

/// A sprite sheet. `path` is an absolute file path, which the frontend turns into an
/// asset-protocol URL with `convertFileSrc`; in the web version it is a URL.
#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq)]
pub struct SheetInfo {
    pub sheet: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, PartialEq)]
pub struct IconSheets {
    pub version: String,
    /// Sheets present in the cache, with their real pixel size.
    pub sheets: Vec<SheetInfo>,
    /// Sheets not downloaded yet: icons on them render as initials.
    pub missing: Vec<String>,
}

/// The sheets where Riot serves them. Each has 10 icons a row.
pub fn online_sheets(base: &Champions) -> IconSheets {
    let mut heights: BTreeMap<&str, u16> = BTreeMap::new();
    for c in base.all() {
        let height = heights.entry(&c.icon.sheet).or_default();
        *height = (*height).max(c.icon.y + c.icon.h);
    }
    let sheets = heights.into_iter().map(|(sheet, height)| SheetInfo {
        sheet: sheet.into(),
        path: base.sprite_url(sheet),
        width: 480,
        height: height.into(),
    });
    IconSheets {
        version: base.version().to_string(),
        sheets: sheets.collect(),
        missing: Vec::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn base() -> Champions {
        Champions::load_bundled().unwrap()
    }

    #[test]
    fn online_sheets_have_the_size_of_the_real_ones() {
        let s = online_sheets(&base());
        assert_eq!(s.sheets.len(), 6);
        assert!(s.missing.is_empty());
        for sheet in &s.sheets {
            // What the downloaded files of 16.23.1 measure.
            assert_eq!((sheet.width, sheet.height), (480, 144), "{sheet:?}");
            assert!(sheet
                .path
                .starts_with("https://ddragon.leagueoflegends.com/"));
        }
    }

    #[test]
    fn index_has_every_champion_with_its_name() {
        let idx = icon_index(&base());
        assert_eq!(idx.version, "16.23.1");
        assert_eq!(idx.champions.len(), 173);
        let wukong = &idx.champions["MonkeyKing"];
        assert_eq!(wukong.name, "Wukong");
        assert_eq!(wukong.sprite.w, 48);
        assert!(wukong.sprite.sheet.starts_with("champion"));
    }
}

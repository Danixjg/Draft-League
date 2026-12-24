//! Every champion, from Riot's Data Dragon.
//!
//! A snapshot (`data/champion.json`) is bundled so tests and the app work offline; the
//! `refresh` binary updates it. The icon sprite sheets are Riot assets: the app downloads
//! them into `.cache/ddragon/{version}/sprite/` (never committed).

use core_model::ChampionId;
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

const CDN: &str = "https://ddragon.leagueoflegends.com/cdn";
const BUNDLED: &str = include_str!("../data/champion.json");

/// Names GRID (or players) use that don't normalise to the Data Dragon `id` or `name`.
const CHAMPION_ALIASES: &[(&str, &str)] = &[
    ("nunu", "Nunu"),
    ("renata", "Renata"),
    ("wukong", "MonkeyKing"),
];

#[derive(Debug, thiserror::Error)]
pub enum ChampionsError {
    #[error("could not parse Data Dragon champion.json: {0}")]
    Parse(#[from] serde_json::Error),
}

/// Where an icon sits on a Data Dragon sprite sheet.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, Deserialize)]
pub struct SpriteRef {
    /// Sheet file name, e.g. `"champion2.png"`.
    #[serde(rename = "sprite")]
    pub sheet: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Champion {
    pub id: ChampionId,
    pub name: String,
    pub icon: SpriteRef,
}

#[derive(Debug)]
pub struct Champions {
    version: String,
    champions: Vec<Champion>,
    by_id: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
}

/// Lowercase, keep only letters and digits: "K'Sante" → "ksante", "Dr. Mundo" → "drmundo".
fn normalise(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[derive(Deserialize)]
struct RawFile {
    version: String,
    data: HashMap<String, RawChampion>,
}

#[derive(Deserialize)]
struct RawChampion {
    id: String,
    name: String,
    image: SpriteRef,
}

impl Champions {
    /// The snapshot bundled with the crate.
    pub fn load_bundled() -> Result<Self, ChampionsError> {
        Self::from_json(BUNDLED)
    }

    /// Build from Data Dragon `champion.json` text.
    pub fn from_json(json: &str) -> Result<Self, ChampionsError> {
        let raw: RawFile = serde_json::from_str(json)?;
        let mut champions: Vec<Champion> = raw
            .data
            .into_values()
            .map(|c| Champion {
                id: ChampionId(c.id),
                name: c.name,
                icon: c.image,
            })
            .collect();
        champions.sort_by(|a, b| a.name.cmp(&b.name));

        let mut by_id = HashMap::new();
        let mut by_name = HashMap::new();
        for (i, c) in champions.iter().enumerate() {
            by_id.insert(c.id.0.clone(), i);
            by_name.insert(normalise(&c.name), i);
            by_name.insert(normalise(&c.id.0), i);
        }
        for (alias, id) in CHAMPION_ALIASES {
            if let Some(&i) = by_id.get(*id) {
                by_name.insert((*alias).to_string(), i);
            }
        }
        Ok(Self {
            version: raw.version,
            champions,
            by_id,
            by_name,
        })
    }

    /// Data Dragon version of the snapshot, e.g. `"16.23.1"`.
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn by_id(&self, id: &ChampionId) -> Option<&Champion> {
        self.by_id.get(&id.0).map(|&i| &self.champions[i])
    }

    /// GRID or human spelling → champion ("K'Sante", "Wukong", "Nunu & Willump", …).
    pub fn resolve_name(&self, name: &str) -> Option<&Champion> {
        let key = normalise(name);
        if key.is_empty() {
            return None;
        }
        self.by_name.get(&key).map(|&i| &self.champions[i])
    }

    /// All champions, sorted by name.
    pub fn all(&self) -> impl Iterator<Item = &Champion> {
        self.champions.iter()
    }

    /// Every sprite sheet the champions use, with its cache path
    /// `{cache_root}/ddragon/{version}/sprite/{sheet}`, sorted by name.
    pub fn sprite_sheets(&self, cache_root: &Path) -> Vec<(String, PathBuf)> {
        // One folder per patch, so two can coexist.
        let dir = cache_root
            .join("ddragon")
            .join(&self.version)
            .join("sprite");
        let mut names: Vec<String> = self
            .champions
            .iter()
            .map(|c| c.icon.sheet.clone())
            .collect();
        names.sort();
        names.dedup();
        names
            .into_iter()
            .map(|n| (n.clone(), dir.join(n)))
            .collect()
    }

    /// Download URL of a sprite sheet for this version.
    pub fn sprite_url(&self, sheet: &str) -> String {
        format!("{CDN}/{}/img/sprite/{sheet}", self.version)
    }
}

/// Folder of the GRID data clone: `STL_DATA_DIR` (passed in as `env`) if set and not
/// empty, else `../stl-hackathon-2026-grid-starter`. Relative paths are taken from the
/// workspace root, not the current directory (`cargo test` runs from each crate's folder).
pub fn stl_data_dir(env: Option<&OsStr>, workspace_root: &Path) -> PathBuf {
    match env.filter(|v| !v.is_empty()).map(Path::new) {
        Some(dir) if dir.is_absolute() => dir.to_path_buf(),
        Some(dir) => workspace_root.join(dir),
        None => workspace_root
            .join("..")
            .join("stl-hackathon-2026-grid-starter"),
    }
}

/// Width and height from a PNG header, or `None` if it isn't a PNG.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    Some((w, h))
}

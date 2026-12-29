//! The site's data file: what the desktop app reads from its cache folder, in one file.
//! It holds records of the licensed matches, so it is built locally, never committed.

use serde::{Deserialize, Serialize};
use views::match_data::MatchData;

/// First bytes of the file. Change the digit when the layout changes.
const MAGIC: &[u8; 8] = b"BLSITE_3";

#[derive(Serialize, Deserialize)]
pub struct SiteData {
    /// The draft model's file.
    pub model: Vec<u8>,
    /// Its test results (`metrics/draft.json`).
    pub metrics: Vec<u8>,
    pub matches: MatchData,
}

impl SiteData {
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let body = bincode::serde::encode_to_vec(self, bincode::config::standard())
            .map_err(|e| e.to_string())?;
        Ok([MAGIC, body.as_slice()].concat())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let body = bytes
            .strip_prefix(MAGIC)
            .ok_or("this isn't the data file this version of the page needs")?;
        bincode::serde::decode_from_slice(body, bincode::config::standard())
            .map(|(data, _)| data)
            .map_err(|e| format!("the data file is damaged: {e}"))
    }
}

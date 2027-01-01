//! What each screen shows, worked out from the match data, the draft model and the draft
//! being prepared. Pure functions and plain data: no window, no network, and no files but
//! for `load`. The desktop app (`crates/app`) and the web version (`crates/web`) both run on this.

pub mod draft_view;
pub mod game_story;
pub mod icons;
#[cfg(feature = "grid")]
pub mod load;
pub mod match_data;
pub mod metrics;
pub mod models;
pub mod reasons;
pub mod replay;
pub mod sandbox;
pub mod saved_draft;
pub mod scout;
pub mod scrim_form;
pub mod scrims;
pub mod stages;
pub mod team_view;
#[cfg(any(test, feature = "test-games"))]
pub mod testing;

use champions::Champions;
use serde::Serialize;

/// What the header shows.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq)]
pub struct AppInfo {
    pub version: String,
    pub data_dragon: String,
    pub champions: u32,
}

pub fn app_info(base: &Champions) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        data_dragon: base.version().to_string(),
        champions: u32::try_from(base.all().count()).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_the_bundled_data_dragon() {
        let info = app_info(&Champions::load_bundled().unwrap());
        assert_eq!(info.data_dragon, "16.23.1");
        assert_eq!(info.champions, 173);
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    }
}

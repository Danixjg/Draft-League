//! The draft model, loaded at startup from the cache (`<cache>/models/draft.bin`).
//!
//! A missing, corrupt or outdated file never stops the app: the Draft screen falls back
//! to an untrained model (suggestions without statistics), a banner says so, and
//! Settings says why.

use crate::metrics;
use champions::Champions;
use draft_engine::{DraftModel, DRAFT_METRICS_FILE, DRAFT_MODEL_FILE};
use serde::Serialize;
use std::path::Path;

/// The model file as Settings shows it.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ModelStatus {
    pub path: String,
    /// Why it isn't loaded: missing, corrupt or outdated.
    pub problem: Option<String>,
    /// Headline held-out results from training, when present.
    pub metrics: Vec<String>,
}

pub struct Models {
    /// Always present: an untrained model when the file can't be used.
    pub draft: DraftModel,
    pub draft_trained: bool,
    pub status: ModelStatus,
}

/// Load the model from `cache_dir`, never failing.
pub fn load_models(cache_dir: &Path, champions: &Champions) -> Models {
    let path = cache_dir.join(DRAFT_MODEL_FILE);
    let draft = DraftModel::load(&path);
    let problem = match &draft {
        Ok(_) => None,
        Err(_) if !path.exists() => Some("not trained yet".into()),
        Err(e) => Some(e.to_string()),
    };
    Models {
        draft_trained: draft.is_ok(),
        draft: draft.unwrap_or_else(|_| DraftModel::train(&[], champions)),
        status: ModelStatus {
            path: path.to_string_lossy().into_owned(),
            problem,
            metrics: metrics::read_lines(&cache_dir.join(DRAFT_METRICS_FILE)),
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;
    use core_model::Side;
    use draft_engine::DraftState;

    fn champs() -> Champions {
        Champions::load_bundled().unwrap()
    }

    #[test]
    fn without_a_model_the_app_still_suggests_and_says_why() {
        let m = load_models(&temp_dir("models-missing"), &champs());
        assert!(!m.draft_trained);
        assert_eq!(m.status.problem.as_deref(), Some("not trained yet"));
        assert!(m.status.path.ends_with("draft.bin"));
        assert!(m.status.metrics.is_empty());
        let s = DraftState::new(Side::Blue);
        assert_eq!(m.draft.suggest_bans(&s, 5).len(), 5);
    }

    #[test]
    fn a_saved_model_is_loaded_with_its_results() {
        let c = champs();
        let cache = temp_dir("models-draft");
        DraftModel::train(&[], &c)
            .save(&cache.join(DRAFT_MODEL_FILE))
            .unwrap();
        let metrics = cache.join(DRAFT_METRICS_FILE);
        std::fs::create_dir_all(metrics.parent().unwrap()).unwrap();
        let results = r#"{"test":{"k":5,"ban_model":{"hits":1,"total":4},"ban_baseline":{"hits":1,"total":5}}}"#;
        std::fs::write(&metrics, results).unwrap();
        let m = load_models(&cache, &c);
        assert!(m.draft_trained);
        assert_eq!(m.status.problem, None);
        assert_eq!(
            m.status.metrics,
            ["Bans: in the top 5 25.0% of the time (popularity 20.0%)"]
        );
    }

    #[test]
    fn a_corrupt_model_reports_why() {
        let cache = temp_dir("models-corrupt");
        let path = cache.join(DRAFT_MODEL_FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"not a model").unwrap();
        let m = load_models(&cache, &champs());
        assert!(!m.draft_trained);
        let problem = m.status.problem.unwrap();
        assert!(problem.contains("not a draft model"), "{problem}");
    }
}

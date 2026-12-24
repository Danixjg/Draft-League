//! The draft model in the cache (`<cache>/models/draft.bin`).
//!
//! A missing, corrupt or outdated file never stops the app: the Draft screen falls back
//! to an untrained model (suggestions without statistics), a banner says so, and
//! Settings says why.

use champions::Champions;
use draft_engine::{DraftModel, DRAFT_METRICS_FILE, DRAFT_MODEL_FILE};
use std::path::Path;
use views::metrics;
use views::models::{ModelStatus, Models};

/// Load the model from `cache_dir`, never failing.
pub fn load_models(cache_dir: &Path, champions: &Champions) -> (Models, ModelStatus) {
    let path = cache_dir.join(DRAFT_MODEL_FILE);
    let draft = DraftModel::load(&path);
    let problem = match &draft {
        Ok(_) => None,
        Err(_) if !path.exists() => Some("not trained yet".into()),
        Err(e) => Some(e.to_string()),
    };
    let models = draft.map_or_else(|_| Models::untrained(champions), Models::trained);
    let results = std::fs::read(cache_dir.join(DRAFT_METRICS_FILE)).unwrap_or_default();
    let status = ModelStatus {
        path: Some(path.to_string_lossy().into_owned()),
        problem,
        metrics: metrics::lines(&results),
    };
    (models, status)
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
        let (m, status) = load_models(&temp_dir("models-missing"), &champs());
        assert!(!m.draft_trained);
        assert_eq!(status.problem.as_deref(), Some("not trained yet"));
        assert!(status.path.unwrap().ends_with("draft.bin"));
        assert!(status.metrics.is_empty());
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
        let (m, status) = load_models(&cache, &c);
        assert!(m.draft_trained);
        assert_eq!(status.problem, None);
        assert_eq!(
            status.metrics,
            ["Bans: in the top 5 25.0% of the time (popularity 20.0%)"]
        );
    }

    #[test]
    fn a_corrupt_model_reports_why() {
        let cache = temp_dir("models-corrupt");
        let path = cache.join(DRAFT_MODEL_FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"not a model").unwrap();
        let (m, status) = load_models(&cache, &champs());
        assert!(!m.draft_trained);
        let problem = status.problem.unwrap();
        assert!(problem.contains("not a draft model"), "{problem}");
    }
}

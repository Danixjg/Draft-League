//! The draft model behind the suggestions, and how Settings describes it.

use crate::metrics::ResultsView;
use champions::Champions;
use draft_engine::DraftModel;
use serde::Serialize;

pub struct Models {
    pub draft: DraftModel,
    /// `false`: suggestions carry no statistics.
    pub draft_trained: bool,
}

impl Models {
    pub fn trained(draft: DraftModel) -> Self {
        Self {
            draft,
            draft_trained: true,
        }
    }

    /// Stands in when there is no trained model: every champion, no statistics.
    pub fn untrained(champions: &Champions) -> Self {
        Self {
            draft: DraftModel::train(&[], champions),
            draft_trained: false,
        }
    }
}

/// The model as Settings shows it.
#[derive(Serialize, specta::Type, Clone, Debug, PartialEq, Eq)]
pub struct ModelStatus {
    /// Its file; `None` in the web version.
    pub path: Option<String>,
    /// Why it isn't loaded: missing, corrupt or outdated.
    pub problem: Option<String>,
    /// How good it is on held-out games, when that was measured.
    pub results: Option<ResultsView>,
}

//! The three trained models the app loads from the cache folder.

use champions::Champions;
use core_model::MatchSource;
use draft_engine::{DraftModel, DRAFT_MODEL_FILE};
use grid_adapter::parallel;
use itemization::{ItemModel, ITEM_MODEL_FILE};
use predict::forest::ForestParams;
use predict::predictor::{train_and_report, OutputPaths};
use predict::zones::Bounds;
use predict::Predictor;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Draft,
    Items,
    Predict,
}

impl Model {
    pub const ALL: [Model; 3] = [Model::Draft, Model::Items, Model::Predict];

    pub fn name(self) -> &'static str {
        match self {
            Model::Draft => "draft suggestions",
            Model::Items => "item builds",
            Model::Predict => "next-minute predictions",
        }
    }
}

/// The models under `cache` that the app couldn't load: not trained yet, damaged, or
/// written by an older version.
pub fn missing(cache: &Path) -> Vec<Model> {
    Model::ALL
        .into_iter()
        .filter(|m| match m {
            Model::Draft => DraftModel::load(&cache.join(DRAFT_MODEL_FILE)).is_err(),
            Model::Items => ItemModel::load(&cache.join(ITEM_MODEL_FILE)).is_err(),
            Model::Predict => Predictor::load(&predict_paths(cache).model).is_err(),
        })
        .collect()
}

/// Train `models` on `source` at the same time and write them under `cache`.
pub fn train<S: MatchSource + Sync>(
    models: &[Model],
    source: &S,
    champions: &Champions,
    cache: &Path,
    threads: usize,
) -> Result<(), String> {
    let one = |model: &Model| {
        let result = match model {
            Model::Draft => {
                let out = draft_engine::OutputPaths::under(cache);
                draft_engine::train_and_report(source, champions, &out)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            Model::Items => {
                let out = itemization::OutputPaths::under(cache);
                itemization::train_and_report(source, champions, &out)
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
            Model::Predict => {
                let params = ForestParams {
                    threads,
                    ..ForestParams::default()
                };
                let out = predict_paths(cache);
                train_and_report(source, &params, Bounds::default(), &out, &|_, _| {})
                    .map(drop)
                    .map_err(|e| e.to_string())
            }
        };
        result.map_err(|e| format!("could not train the {} model: {e}", model.name()))
    };
    parallel::map(models.len(), models, one)
        .into_iter()
        .collect()
}

fn predict_paths(cache: &Path) -> OutputPaths {
    OutputPaths {
        model: cache.join("models").join("predict.bin"),
        metrics: cache.join("metrics").join("predict.json"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;
    use predict::cli::SyntheticSource;

    #[test]
    fn models_are_trained_once_and_again_only_when_they_cannot_be_loaded() {
        let cache = temp_dir("models");
        assert_eq!(missing(&cache), Model::ALL);
        let champions = Champions::load_bundled().unwrap();
        let games = SyntheticSource::new(12);
        train(&Model::ALL, &games, &champions, &cache, 2).unwrap();
        assert_eq!(missing(&cache), []);

        // As left by an older version of the app, or a full disk.
        std::fs::write(cache.join("models").join("draft.bin"), "old").unwrap();
        assert_eq!(missing(&cache), [Model::Draft]);
        let items = cache.join("models").join("items.bin");
        let before = std::fs::metadata(&items).unwrap().modified().unwrap();
        train(&[Model::Draft], &games, &champions, &cache, 2).unwrap();
        assert_eq!(missing(&cache), []);
        let after = std::fs::metadata(&items).unwrap().modified().unwrap();
        assert_eq!(before, after, "the others stay as they are");
    }

    #[test]
    fn a_model_that_cannot_be_trained_is_named() {
        let cache = temp_dir("models-none");
        let champions = Champions::load_bundled().unwrap();
        let none = SyntheticSource::new(0);
        let e = train(&[Model::Predict], &none, &champions, &cache, 1).unwrap_err();
        assert!(e.contains(Model::Predict.name()), "{e}");
    }
}

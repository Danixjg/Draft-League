//! Process-wide state owned by the Tauri app and the startup sequence.

use crate::games::{GameStore, GamesReady};
use crate::games_cache::{this_build, GamesCache};
use crate::models::load_models;
use crate::saved_draft::{self, DRAFT_FILE};
use crate::scrim_store::{ScrimStore, GONE};
use crate::settings::{Settings, SETTINGS_FILE};
use crate::{ddragon, paths};
use champions::Champions;
use core_model::GameRecord;
use draft_engine::DraftModel;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use tauri::Manager;
use tauri_specta::Event;
use views::load::load_games;
use views::models::{ModelStatus, Models};
use views::sandbox::Sandbox;
use views::scrim_form::{
    changed, games_from, new_form, our_name, Around, ScrimForm, ScrimFormView,
};
use views::scrims::{scrim_view, scrims_view, ScrimFilter, ScrimView, ScrimsView};

/// The folder of the saved scrims, inside the app's config directory.
const SCRIMS_DIR: &str = "scrims";

/// Sent when the background download of sprite sheets finishes; the UI reloads
/// `icon_sheets` and the initials are replaced by icons.
#[derive(Serialize, Deserialize, specta::Type, tauri_specta::Event, Clone, Debug)]
pub struct SheetsReady {
    /// Downloads that failed (empty when everything is cached).
    pub errors: Vec<String>,
}

pub struct AppState {
    champions: RwLock<Arc<Champions>>,
    paths: RwLock<paths::ResolvedPaths>,
    models: RwLock<(Arc<Models>, ModelStatus)>,
    sandbox: Mutex<Sandbox>,
    /// Environment and directories, without the user's settings.
    inputs: paths::PathInputs,
    settings_file: PathBuf,
    /// Where the draft is saved, next to `settings_file`.
    draft_file: PathBuf,
    games: GameStore,
    /// The team's saved scrims, next to `settings_file`.
    scrims: ScrimStore,
}

impl AppState {
    /// `inputs` without the user's settings; they are read from `settings_file`.
    pub fn new(champions: Champions, inputs: paths::PathInputs, settings_file: PathBuf) -> Self {
        let paths = paths::resolve(&with_settings(&inputs, &Settings::load(&settings_file)));
        let (models, status) = load_models(&paths.cache_dir, &champions);
        let draft_file = settings_file.with_file_name(DRAFT_FILE);
        let sandbox = saved_draft::load_or_default(&draft_file, &champions);
        let scrims = ScrimStore::new(settings_file.with_file_name(SCRIMS_DIR));
        Self {
            champions: RwLock::new(Arc::new(champions)),
            paths: RwLock::new(paths),
            models: RwLock::new((Arc::new(models), status)),
            sandbox: Mutex::new(sandbox),
            inputs,
            settings_file,
            draft_file,
            games: GameStore::default(),
            scrims,
        }
    }

    /// The current champion/item base (shared, cheap to clone).
    pub fn champions(&self) -> Result<Arc<Champions>, String> {
        self.champions
            .read()
            .map(|c| Arc::clone(&c))
            .map_err(|_| "champion data lock poisoned".to_string())
    }

    pub fn paths(&self) -> Result<paths::ResolvedPaths, String> {
        self.paths
            .read()
            .map(|p| p.clone())
            .map_err(|_| "paths lock poisoned".to_string())
    }

    pub fn cache_dir(&self) -> Result<PathBuf, String> {
        Ok(self.paths()?.cache_dir)
    }

    /// The trained model (loaded once at startup; an untrained one if missing).
    pub fn models(&self) -> Result<Arc<Models>, String> {
        Ok(Arc::clone(&self.lock_models()?.0))
    }

    /// Bring the trained model up to date with the games that were read: they may be newer
    /// than the training, and the latest games say most.
    pub fn know_games(&self, games: &[GameRecord]) -> Result<(), String> {
        let champions = self.champions()?;
        let before = self.models()?;
        if before.draft_trained && !games.is_empty() {
            let draft = DraftModel::train(games, &champions).with_weights(before.draft.weights);
            let mut models = self
                .models
                .write()
                .map_err(|_| "models lock poisoned".to_string())?;
            models.0 = Arc::new(Models::trained(draft));
        }
        Ok(())
    }

    /// Whether the model is loaded, and how good it is.
    pub fn model_status(&self) -> Result<ModelStatus, String> {
        Ok(self.lock_models()?.1.clone())
    }

    fn lock_models(&self) -> Result<RwLockReadGuard<'_, (Arc<Models>, ModelStatus)>, String> {
        self.models
            .read()
            .map_err(|_| "models lock poisoned".to_string())
    }

    /// The pro games (loaded in the background; see [`load_games_in_background`]).
    pub fn games(&self) -> &GameStore {
        &self.games
    }

    pub fn settings(&self) -> Settings {
        Settings::load(&self.settings_file)
    }

    pub fn scrims(&self) -> &ScrimStore {
        &self.scrims
    }

    /// The form for the finished games that aren't saved.
    pub fn scrim_form(&self) -> Result<ScrimFormView, String> {
        let champions = self.champions()?;
        let models = self.models()?;
        let games = self.games.games();
        let scrims = self.scrims.read().scrims;
        let by = self.settings().name.unwrap_or_default();
        self.with_sandbox(|s| {
            let around = Around {
                games: &games,
                model: &models.draft,
                champions: &champions,
                scrims: &scrims,
                by: &by,
            };
            new_form(s, &around)
        })?
    }

    /// Keep the games of the filled-in form. A second try after a failure writes the
    /// same files, so no game is kept twice.
    pub fn save_scrims(&self, form: &ScrimForm, now: &str) -> Result<(), String> {
        let games = self.games.games();
        let saved = self.scrims.read().scrims;
        // The block's id is on disk before any file that carries it.
        self.edit_sandbox(|s| s.block(new_block_id))?;
        // The draft is held until the games are marked, so that an undo in between
        // can't mark a game as saved that isn't.
        self.edit_sandbox(|s| {
            let us = our_name(s, &games);
            let block = s.block(new_block_id);
            let new = games_from(s, &us, form, &block, now, &saved)?;
            self.scrims.save(&new)?;
            s.mark_saved();
            Ok::<_, String>(())
        })??;
        self.keep_name(&form.by);
        Ok(())
    }

    /// The saved games that `filter` keeps.
    pub fn scrims_index(&self, filter: &ScrimFilter) -> Result<ScrimsView, String> {
        let champions = self.champions()?;
        let read = self.scrims.read();
        let folder = self.scrims.dir().display().to_string();
        Ok(scrims_view(
            &read.scrims,
            read.unreadable,
            folder,
            filter,
            &champions,
        ))
    }

    /// One saved game, its form filled in with the coach's name.
    pub fn scrim_open(&self, id: &str) -> Result<ScrimView, String> {
        let champions = self.champions()?;
        let scrims = self.scrims.read().scrims;
        let scrim = scrims.iter().find(|s| s.id == id).ok_or(GONE)?;
        let mut view = scrim_view(scrim, &scrims, &champions)?;
        view.edit.form.by = self.settings().name.unwrap_or_default();
        Ok(view)
    }

    /// Correct a saved game, and answer with it as it now is.
    pub fn change_scrim(&self, id: &str, form: &ScrimForm, now: &str) -> Result<ScrimView, String> {
        // Looked up first: saving a game that is gone would make a new file for it.
        let scrims = self.scrims.read().scrims;
        let scrim = scrims.iter().find(|s| s.id == id).ok_or(GONE)?;
        self.scrims.save(&[changed(scrim, form, now)?])?;
        self.keep_name(&form.by);
        self.scrim_open(id)
    }

    /// Move a saved game to the folder of the deleted ones.
    pub fn delete_scrim(&self, id: &str) -> Result<(), String> {
        self.scrims.delete(id)
    }

    /// Fill in the coach's name from now on. Only the name is changed: applying the
    /// settings would reload the model and lose what it learnt from the latest games.
    fn keep_name(&self, name: &str) {
        // A blank one would wipe the name that is there.
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        // Settings that can't be read are left as they are, not replaced by defaults.
        let saved = Settings::try_load(&self.settings_file).and_then(|mut settings| {
            settings.name = Some(name.to_string());
            settings.save(&self.settings_file)
        });
        if let Err(e) = saved {
            eprintln!("name not saved: {e}");
        }
    }

    /// Save new settings, resolve the paths again and reload the model from
    /// the (possibly new) cache. The model learns the games that were read again, unless
    /// the data folder changed: then they are the old folder's.
    pub fn apply_settings(&self, settings: Settings) -> Result<paths::ResolvedPaths, String> {
        let settings = settings.normalized();
        settings.save(&self.settings_file)?;
        let resolved = paths::resolve(&with_settings(&self.inputs, &settings));
        let same_data = resolved.data_dir == self.paths()?.data_dir;
        let (models, status) = load_models(&resolved.cache_dir, &*self.champions()?);
        *self
            .paths
            .write()
            .map_err(|_| "paths lock poisoned".to_string())? = resolved.clone();
        *self
            .models
            .write()
            .map_err(|_| "models lock poisoned".to_string())? = (Arc::new(models), status);
        if same_data {
            self.know_games(&self.games.games())?;
        }
        Ok(resolved)
    }

    /// Read the draft while holding its lock.
    pub fn with_sandbox<T>(&self, f: impl FnOnce(&Sandbox) -> T) -> Result<T, String> {
        Ok(f(&*self.lock_sandbox()?))
    }

    /// Change the draft and save it. If saving fails the change still
    /// stands and the failure is logged.
    pub fn edit_sandbox<T>(&self, f: impl FnOnce(&mut Sandbox) -> T) -> Result<T, String> {
        let mut sandbox = self.lock_sandbox()?;
        let out = f(&mut sandbox);
        if let Err(e) = saved_draft::save(&self.draft_file, &sandbox) {
            eprintln!("draft not saved: {e}");
        }
        Ok(out)
    }

    fn lock_sandbox(&self) -> Result<std::sync::MutexGuard<'_, Sandbox>, String> {
        self.sandbox
            .lock()
            .map_err(|_| "sandbox lock poisoned".to_string())
    }
}

/// A new block's id: 16 hex digits from the system's randomness, which seeds
/// [`RandomState`].
fn new_block_id() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}

/// Environment and Tauri directories → resolved paths.
fn path_inputs(app: &tauri::App) -> paths::PathInputs {
    let env_path = |name| std::env::var_os(name).map(PathBuf::from);
    let mut search_from = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        search_from.push(cwd);
    }
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        search_from.push(exe_dir);
    }
    paths::PathInputs {
        env_data_dir: env_path("STL_DATA_DIR"),
        env_cache_dir: env_path("BL_CACHE_DIR"),
        setting_data_dir: None,
        setting_cache_dir: None,
        search_from,
        app_data_dir: app.path().app_local_data_dir().ok(),
    }
}

fn with_settings(inputs: &paths::PathInputs, s: &Settings) -> paths::PathInputs {
    paths::PathInputs {
        setting_data_dir: s.data_path(),
        setting_cache_dir: s.cache_path(),
        ..inputs.clone()
    }
}

/// Let the webview load cached Data Dragon images through the asset protocol.
pub fn allow_assets(app: &tauri::AppHandle, cache_dir: &Path) -> Result<(), String> {
    let dir = cache_dir.join("ddragon");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    app.asset_protocol_scope()
        .allow_directory(&dir, true)
        .map_err(|e| e.to_string())
}

/// Download missing sprite sheets off the main thread.
pub fn download_missing_assets(app: tauri::AppHandle, base: Arc<Champions>, cache_dir: PathBuf) {
    std::thread::spawn(move || {
        let plan = ddragon::missing_assets(&base, &cache_dir);
        let errors = if plan.is_empty() {
            Vec::new()
        } else {
            ddragon::fetch_all(&plan, &ddragon::http_get)
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        for e in &errors {
            eprintln!("Data Dragon: {e}");
        }
        if let Err(e) = (SheetsReady { errors }).emit(&app) {
            eprintln!("could not notify the UI: {e}");
        }
    });
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let base = Champions::load_bundled()?;
    let settings_file = app.path().app_config_dir()?.join(SETTINGS_FILE);
    let state = AppState::new(base, path_inputs(app), settings_file);
    let cache_dir = state.cache_dir()?;
    let champions = state.champions()?;
    app.manage(state);

    let handle = app.handle().clone();
    allow_assets(&handle, &cache_dir)?;
    download_missing_assets(handle.clone(), champions, cache_dir);
    load_games_in_background(handle);
    Ok(())
}

/// (Re)load the pro games from the current data path on a background thread;
/// `GamesReady` fires when done. The first start reads every feed; later ones read
/// the kept result, until the match data or the app changes.
pub fn load_games_in_background(app: tauri::AppHandle) {
    let state = app.state::<AppState>();
    let paths = state.paths().ok();
    let cache_dir = paths.as_ref().map(|p| p.cache_dir.clone());
    let data_dir = paths.and_then(|p| p.data_dir);
    let generation = state.games().begin(data_dir.is_some());
    let (Some(dir), Some(cache_dir)) = (data_dir, cache_dir) else {
        return;
    };
    std::thread::spawn(move || {
        let cache = GamesCache::new(&cache_dir, &dir, &this_build());
        let result = cache.load_or_read(|| load_games(&dir));
        let state = app.state::<AppState>();
        if let Some(status) = state.games().finish(generation, result) {
            if let Err(e) = state.know_games(&state.games().games()) {
                eprintln!("the model doesn't know the latest games: {e}");
            }
            if let Err(e) = (GamesReady { status }).emit(&app) {
                eprintln!("could not notify the UI: {e}");
            }
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;
    use core_model::Side;
    use draft_engine::{Weights, DRAFT_MODEL_FILE};
    use views::match_data::MatchData;
    use views::scrim_form::ScrimForm;
    use views::scrims::ScrimFilter;
    use views::testing::game;

    #[test]
    fn a_trained_model_learns_the_games_that_were_read() {
        let dir = temp_dir("state-games");
        let games = [1, 2].map(|n| game(n, "LCS", "2026-01-10", "A", "B", Side::Blue));
        let app = start(&dir);
        app.know_games(&games).unwrap();
        assert!(!app.models().unwrap().draft_trained, "nothing to update");

        let mut weights = Weights::default();
        weights.pick[0][0] = 0.7;
        let champions = Champions::load_bundled().unwrap();
        let trained = DraftModel::train(&games[..1], &champions).with_weights(weights);
        trained
            .save(&dir.join("cache").join(DRAFT_MODEL_FILE))
            .unwrap();
        let app = start(&dir);
        app.know_games(&[]).unwrap();
        assert_eq!(app.models().unwrap().draft.games(), 1);
        app.know_games(&games).unwrap();
        let models = app.models().unwrap();
        assert_eq!((models.draft.games(), models.draft.weights), (2, weights));
    }

    /// The app as started with its config and cache folders in `dir`.
    fn start(dir: &Path) -> AppState {
        let inputs = paths::PathInputs {
            env_cache_dir: Some(dir.join("cache")),
            ..Default::default()
        };
        AppState::new(
            Champions::load_bundled().unwrap(),
            inputs,
            dir.join(SETTINGS_FILE),
        )
    }

    #[test]
    fn a_draft_survives_closing_the_app() {
        let dir = temp_dir("state-draft");
        let app = start(&dir);
        let champions = app.champions().unwrap();
        app.edit_sandbox(|s| s.apply(&champions, "Jinx"))
            .unwrap()
            .unwrap();
        let before = app.with_sandbox(|s| s.clone()).unwrap();
        drop(app);
        let after = start(&dir).with_sandbox(|s| s.clone()).unwrap();
        assert_eq!(after.state.actions.len(), 1);
        assert_eq!(after, before);
    }

    #[test]
    fn an_unreadable_draft_is_kept_aside_and_the_app_starts_fresh() {
        let dir = temp_dir("state-draft-broken");
        std::fs::write(dir.join(DRAFT_FILE), "{broken").unwrap();
        let app = start(&dir);
        assert_eq!(app.with_sandbox(|s| s.clone()), Ok(Sandbox::default()));
        app.edit_sandbox(|s| s.end_series()).unwrap();
        let kept = std::fs::read_to_string(dir.join("draft.json.bad")).unwrap_or_default();
        assert_eq!(kept, "{broken");
    }

    const NOW: &str = "2026-12-29T18:42:00.000Z";
    const LATER: &str = "2026-12-29T19:10:00.000Z";

    /// Draft whatever is left of the game on screen and finish it.
    fn finish_game(s: &mut Sandbox, champions: &Champions, we_won: bool) {
        while s.state.next_turn().is_some() {
            // The first champion the rules still allow.
            let allowed = champions.all().any(|c| s.apply(champions, &c.id.0).is_ok());
            assert!(allowed);
        }
        s.next_game(Some(we_won)).unwrap();
    }

    /// A scrim of 3 whose first `n` games are finished.
    fn play_scrim(app: &AppState, n: u8) {
        let champions = app.champions().unwrap();
        app.edit_sandbox(|s| {
            s.start_scrim(3).unwrap();
            for _ in 0..n {
                finish_game(s, &champions, true);
            }
        })
        .unwrap();
    }

    /// The form with everything typed that a coach has to.
    fn filled(app: &AppState) -> ScrimForm {
        let mut form = app.scrim_form().unwrap().form;
        form.them = "Other team".into();
        form.date = "2026-12-29".into();
        form.by = "Coach A".into();
        for game in &mut form.games {
            for pick in &mut game.ours {
                pick.player = format!("Player {:?}", pick.role);
            }
        }
        form
    }

    #[test]
    fn a_second_try_after_a_failure_saves_every_game_once() {
        let dir = temp_dir("state-scrims-retry");
        let app = start(&dir);
        play_scrim(&app, 2);
        std::fs::write(app.scrims().dir(), "in the way").unwrap();
        let form = filled(&app);
        assert!(app.save_scrims(&form, NOW).is_err(), "no folder");
        std::fs::remove_file(app.scrims().dir()).unwrap();
        // Now game 1 can be written and game 2 can't.
        let block = app.with_sandbox(|s| s.saved.clone()).unwrap().unwrap().id;
        let second = app
            .scrims()
            .dir()
            .join(format!("2026-12-29-{block}-2.scrim.json"));
        std::fs::create_dir_all(&second).unwrap();
        assert!(app.save_scrims(&form, NOW).is_err(), "halfway");
        assert_eq!(app.with_sandbox(|s| s.unsaved()).unwrap(), [1, 2]);
        std::fs::remove_dir(&second).unwrap();
        // Closed and opened again in between.
        let app = start(&dir);
        app.save_scrims(&form, NOW).unwrap();
        app.save_scrims(&form, NOW).unwrap_err();
        let saved = app.scrims().read().scrims;
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].log.len(), 1, "trying again is no change");
        assert!(app.with_sandbox(|s| s.unsaved()).unwrap().is_empty());
        assert_eq!(app.settings().name.as_deref(), Some("Coach A"));
    }

    #[test]
    fn a_changed_game_replaces_its_file() {
        let dir = temp_dir("state-scrims-change");
        let app = start(&dir);
        play_scrim(&app, 2);
        app.save_scrims(&filled(&app), NOW).unwrap();
        let champions = app.champions().unwrap();
        app.edit_sandbox(|s| {
            assert!(s.undo());
            finish_game(s, &champions, false);
        })
        .unwrap();
        assert_eq!(app.with_sandbox(|s| s.unsaved()).unwrap(), [2]);
        assert_eq!(app.scrim_form().unwrap().form.by, "Coach A");
        app.save_scrims(&filled(&app), LATER).unwrap();
        let saved = app.scrims().read().scrims;
        assert_eq!(std::fs::read_dir(app.scrims().dir()).unwrap().count(), 2);
        assert_eq!(saved.len(), 2);
        assert_eq!((saved[1].game, saved[1].we_won), (2, Some(false)));
        let at: Vec<_> = saved[1].log.iter().map(|e| e.at.as_str()).collect();
        assert_eq!(at, [NOW, LATER]);
    }

    #[test]
    fn saving_a_scrim_changes_only_the_name_in_the_settings() {
        let dir = temp_dir("state-scrims-settings");
        let folders = Settings {
            data_dir: Some(dir.join("grid").to_string_lossy().into_owned()),
            cache_dir: Some(dir.join("cache").to_string_lossy().into_owned()),
            name: None,
        };
        folders.save(&dir.join(SETTINGS_FILE)).unwrap();
        let app = start(&dir);
        play_scrim(&app, 1);
        app.save_scrims(&filled(&app), NOW).unwrap();
        let expected = Settings {
            name: Some("Coach A".into()),
            ..folders
        };
        assert_eq!(app.settings(), expected);
    }

    #[test]
    fn settings_that_cant_be_read_are_not_written_over() {
        let dir = temp_dir("state-scrims-broken-settings");
        std::fs::write(dir.join(SETTINGS_FILE), "{broken").unwrap();
        let app = start(&dir);
        play_scrim(&app, 1);
        app.save_scrims(&filled(&app), NOW).unwrap();
        assert_eq!(app.scrims().read().scrims.len(), 1);
        let kept = std::fs::read_to_string(dir.join(SETTINGS_FILE)).unwrap();
        assert_eq!(kept, "{broken");
    }

    #[test]
    fn saving_the_settings_keeps_the_games_the_model_knows() {
        let dir = temp_dir("state-settings-games");
        let games = [1, 2].map(|n| game(n, "LCS", "2026-01-10", "A", "B", Side::Blue));
        let champions = Champions::load_bundled().unwrap();
        DraftModel::train(&games[..1], &champions)
            .save(&dir.join("cache").join(DRAFT_MODEL_FILE))
            .unwrap();
        let app = start(&dir);
        let generation = app.games().begin(true);
        let data = MatchData {
            games: games.to_vec(),
            ..Default::default()
        };
        app.games().finish(generation, Ok((data, Vec::new())));
        app.know_games(&games).unwrap();
        app.apply_settings(Settings {
            name: Some("Coach A".into()),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(app.models().unwrap().draft.games(), 2);
    }

    #[test]
    fn the_form_opens_when_the_scrim_folder_cant_be_listed() {
        let dir = temp_dir("state-scrims-unlistable");
        let app = start(&dir);
        play_scrim(&app, 1);
        std::fs::write(app.scrims().dir(), "in the way").unwrap();
        assert_eq!(app.scrim_form().unwrap().form.games.len(), 1);
    }

    #[test]
    fn a_saved_game_is_corrected_and_deleted() {
        let dir = temp_dir("state-scrims-correct");
        let app = start(&dir);
        play_scrim(&app, 1);
        app.save_scrims(&filled(&app), NOW).unwrap();
        let index = app.scrims_index(&ScrimFilter::default()).unwrap();
        assert_eq!((index.total, index.games, index.wins), (1, 1, 1));
        assert_eq!(index.folder, app.scrims().dir().display().to_string());
        let id = index.rows[0].id.clone();

        let mut form = app.scrim_open(&id).unwrap().edit.form;
        assert_eq!(form.by, "Coach A", "the name from Settings");
        form.by = "Analyst B".into();
        form.them = "Third team".into();
        form.games[0].we_won = Some(false);
        let view = app.change_scrim(&id, &form, LATER).unwrap();
        assert_eq!((view.row.them.as_str(), view.log.len()), ("Third team", 2));
        assert_eq!(view.edit.form.by, "Analyst B");
        assert_eq!(view.edit.opponents, ["Third team"]);
        assert_eq!(app.settings().name.as_deref(), Some("Analyst B"));
        assert_eq!(app.scrims().read().scrims[0].we_won, Some(false));
        assert_eq!(std::fs::read_dir(app.scrims().dir()).unwrap().count(), 1);

        app.delete_scrim(&id).unwrap();
        let gone = "This game is no longer there.".to_string();
        assert_eq!(app.scrim_open(&id), Err(gone.clone()));
        assert_eq!(app.change_scrim(&id, &form, LATER), Err(gone.clone()));
        assert_eq!(app.delete_scrim(&id), Err(gone));
        assert!(app.scrims().read().scrims.is_empty(), "nothing is written");
        // Only the folder of the deleted games is left.
        assert_eq!(std::fs::read_dir(app.scrims().dir()).unwrap().count(), 1);
    }
}

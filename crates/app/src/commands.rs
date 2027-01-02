//! Thin `#[tauri::command]` wrappers: read the state, call a pure function, return
//! a serde type. No logic lives here. Errors are plain strings for the UI.

use crate::settings::{champion_data, path_views, Settings, SettingsView};
use crate::AppState;
use core_model::{Role, Side};
use tauri::State;
use views::draft_view::DraftView;
use views::icons::{icon_index as index_of, IconIndex, IconSheets};
use views::models::ModelStatus;
use views::replay::{self, Replay, ReplayIndex};
use views::sandbox::Sandbox;
use views::scout::{self, ScoutFilter, ScoutIndex, ScoutView};
use views::scrim_form::{ScrimForm, ScrimFormView};
use views::scrims::{ScrimFilter, ScrimView, ScrimsView};
use views::team_view::TeamRef;
use views::AppInfo;

#[tauri::command]
#[specta::specta]
pub fn app_info(state: State<'_, AppState>) -> Result<AppInfo, String> {
    Ok(views::app_info(&*state.champions()?))
}

/// Where every icon sits on the sprite sheets (load once per session).
#[tauri::command]
#[specta::specta]
pub fn icon_index(state: State<'_, AppState>) -> Result<IconIndex, String> {
    Ok(index_of(&*state.champions()?))
}

/// Cached sprite sheets with their sizes, and the ones still downloading.
#[tauri::command]
#[specta::specta]
pub fn icon_sheets(state: State<'_, AppState>) -> Result<IconSheets, String> {
    Ok(crate::icons::icon_sheets(
        &*state.champions()?,
        &state.cache_dir()?,
    ))
}

fn sandbox_view(state: &AppState, role: Option<Role>) -> Result<DraftView, String> {
    let champions = state.champions()?;
    let models = state.models()?;
    let (games, status) = (state.games().games(), state.games().status());
    state.with_sandbox(|s| s.view(&models, &games, &status, &champions, role))
}

/// The draft with suggestions for the side to move. `role` narrows pick suggestions to
/// one role (default: any that is still open).
#[tauri::command]
#[specta::specta]
pub fn draft_suggest(state: State<'_, AppState>, role: Option<Role>) -> Result<DraftView, String> {
    sandbox_view(&state, role)
}

/// Ban or pick `champion` for the side to move.
#[tauri::command]
#[specta::specta]
pub fn draft_apply(state: State<'_, AppState>, champion: String) -> Result<DraftView, String> {
    let champions = state.champions()?;
    state.edit_sandbox(|s| s.apply(&champions, &champion))??;
    sandbox_view(&state, None)
}

/// The side to move doesn't use its ban.
#[tauri::command]
#[specta::specta]
pub fn draft_skip_ban(state: State<'_, AppState>) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.skip_ban())??;
    sandbox_view(&state, None)
}

#[tauri::command]
#[specta::specta]
pub fn draft_undo(state: State<'_, AppState>) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.undo())?;
    sandbox_view(&state, None)
}

/// Set our side and whether we draft first. What was entered stays, with the team whose
/// turn it was.
#[tauri::command]
#[specta::specta]
pub fn draft_arrange(
    state: State<'_, AppState>,
    our_side: Side,
    we_draft_first: bool,
) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.arrange(our_side, we_draft_first))??;
    sandbox_view(&state, None)
}

/// Start this game's draft over.
#[tauri::command]
#[specta::specta]
pub fn draft_reset(state: State<'_, AppState>) -> Result<DraftView, String> {
    state.edit_sandbox(Sandbox::reset)?;
    sandbox_view(&state, None)
}

/// Start a best-of series (1, 3 or 5) from an empty game 1; a `scrim` plays every game.
#[tauri::command]
#[specta::specta]
pub fn draft_series_start(
    state: State<'_, AppState>,
    best_of: u8,
    scrim: bool,
) -> Result<DraftView, String> {
    state.edit_sandbox(|s| {
        if scrim {
            s.start_scrim(best_of)
        } else {
            s.start_series(best_of)
        }
    })??;
    sandbox_view(&state, None)
}

/// Finish the current game (with its result, if known) and start the next one; if that
/// game decided the series, its draft stays on screen.
#[tauri::command]
#[specta::specta]
pub fn draft_series_next(
    state: State<'_, AppState>,
    we_won: Option<bool>,
) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.next_game(we_won))??;
    sandbox_view(&state, None)
}

/// Choose our own team.
#[tauri::command]
#[specta::specta]
pub fn draft_set_us(state: State<'_, AppState>, team: TeamRef) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.set_us(team))??;
    sandbox_view(&state, None)
}

/// Choose the team this draft prepares for (`null`: none).
#[tauri::command]
#[specta::specta]
pub fn draft_set_opponent(
    state: State<'_, AppState>,
    team: Option<TeamRef>,
) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.set_opponent(team))??;
    sandbox_view(&state, None)
}

/// Leave the series; the current draft stays, without locks.
#[tauri::command]
#[specta::specta]
pub fn draft_series_end(state: State<'_, AppState>) -> Result<DraftView, String> {
    state.edit_sandbox(|s| s.end_series())?;
    sandbox_view(&state, None)
}

/// The form for the finished games of the series that aren't saved as scrims.
#[tauri::command(async)]
#[specta::specta]
pub fn scrims_form(state: State<'_, AppState>) -> Result<ScrimFormView, String> {
    state.scrim_form()
}

/// Save the games of the filled-in form; `now` is the time in UTC.
#[tauri::command(async)]
#[specta::specta]
pub fn scrims_save(
    state: State<'_, AppState>,
    form: ScrimForm,
    now: String,
) -> Result<DraftView, String> {
    state.save_scrims(&form, &now)?;
    sandbox_view(&state, None)
}

/// The saved scrims that `filter` keeps.
#[tauri::command(async)]
#[specta::specta]
pub fn scrims_index(state: State<'_, AppState>, filter: ScrimFilter) -> Result<ScrimsView, String> {
    state.scrims_index(&filter)
}

/// One saved scrim, opened.
#[tauri::command(async)]
#[specta::specta]
pub fn scrim_open(state: State<'_, AppState>, id: String) -> Result<ScrimView, String> {
    state.scrim_open(&id)
}

/// Correct a saved scrim with the filled-in form; `now` is the time in UTC.
#[tauri::command(async)]
#[specta::specta]
pub fn scrim_change(
    state: State<'_, AppState>,
    id: String,
    form: ScrimForm,
    now: String,
) -> Result<ScrimView, String> {
    state.change_scrim(&id, &form, &now)
}

/// Move a saved scrim to the folder of the deleted ones.
#[tauri::command(async)]
#[specta::specta]
pub fn scrim_delete(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.delete_scrim(&id)
}

/// Whether the draft model is loaded, and if not, why.
#[tauri::command]
#[specta::specta]
pub fn model_status(state: State<'_, AppState>) -> Result<ModelStatus, String> {
    state.model_status()
}

fn settings_view_of(state: &AppState) -> Result<SettingsView, String> {
    let champions = state.champions()?;
    let paths = state.paths()?;
    let (data_dir, cache_dir) = path_views(&paths);
    Ok(SettingsView {
        saved: state.settings(),
        data_dir,
        cache_dir,
        model: state.model_status()?,
        champion_data: champion_data(
            &champions,
            &crate::icons::icon_sheets(&champions, &paths.cache_dir),
        ),
    })
}

/// The Settings screen: paths and where they come from, the model, champion data.
#[tauri::command]
#[specta::specta]
pub fn settings_view(state: State<'_, AppState>) -> Result<SettingsView, String> {
    settings_view_of(&state)
}

/// Save the data and cache paths (blank = default), then reload the model and
/// let the webview read images from the new cache.
#[tauri::command(async)]
#[specta::specta]
pub fn settings_save(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<SettingsView, String> {
    let before = state.paths()?.data_dir;
    let resolved = state.apply_settings(settings)?;
    crate::state::allow_assets(&app, &resolved.cache_dir)?;
    if resolved.data_dir != before {
        crate::state::load_games_in_background(app.clone());
    }
    settings_view_of(&state)
}

/// Download any missing champion icons now (in the background; `SheetsReady` fires
/// when done).
#[tauri::command]
#[specta::specta]
pub fn assets_download(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    crate::state::download_missing_assets(app, state.champions()?, state.cache_dir()?);
    Ok(())
}

/// The Scout screen's pickers: load status, teams (most games first), events, and the
/// team to open on.
#[tauri::command]
#[specta::specta]
pub fn scout_index(state: State<'_, AppState>) -> Result<ScoutIndex, String> {
    let (games, status) = (state.games().games(), state.games().status());
    state.with_sandbox(|s| {
        let us = s.our_team(&games);
        scout::scout_index(&games, status, us, s.opponent.as_ref())
    })
}

/// The series that can be replayed.
#[tauri::command(async)]
#[specta::specta]
pub fn replay_index(state: State<'_, AppState>) -> Result<ReplayIndex, String> {
    let (games, status) = (state.games().games(), state.games().status());
    Ok(replay::replay_index(&games, status, &*state.champions()?))
}

/// A series as `team` would have seen it, with only the games before it.
#[tauri::command(async)]
#[specta::specta]
pub fn replay_series(
    state: State<'_, AppState>,
    series: String,
    team: String,
) -> Result<Replay, String> {
    let (champions, models) = (state.champions()?, state.models()?);
    replay::replay(&state.games().games(), &models, &champions, &series, &team)
}

/// One team's picks, bans and first objectives over the filtered games
/// (`None` when the team has no games).
#[tauri::command]
#[specta::specta]
pub fn scout_team(
    state: State<'_, AppState>,
    team: String,
    filter: ScoutFilter,
) -> Result<Option<ScoutView>, String> {
    let champions = state.champions()?;
    Ok(scout::scout_view(
        &state.games().games(),
        &team,
        &filter,
        &champions,
    ))
}

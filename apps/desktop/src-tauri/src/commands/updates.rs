//! Updates, helper installation and uninstall.

use tauri::{AppHandle, State};

use crate::errors::{AppError, AppResult};
use crate::services::privileged::{self, HelperInfo};
use crate::services::uninstall::{self, UninstallPlan};
use crate::services::updater::{self, AvailableUpdate, UpdateStatus};
use crate::state::AppState;

#[tauri::command]
pub async fn get_update_status(state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(updater::status(&*state.updates.lock().await))
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<AvailableUpdate>> {
    updater::check(&app, &state.updates).await
}

/// Download, verify and install. `approved` is set by the confirmation dialog.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    approved: bool,
) -> AppResult<String> {
    if !approved {
        return Err(AppError::Invalid(
            "installing an update requires explicit approval".into(),
        ));
    }
    updater::install(&app, &state.updates, |_, _| {}).await
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}

/// Install or update the helper bundled in the AppImage (pkexec prompt).
#[tauri::command]
pub async fn install_helper(state: State<'_, AppState>, approved: bool) -> AppResult<HelperInfo> {
    if !approved {
        return Err(AppError::Invalid(
            "installing the helper requires explicit approval".into(),
        ));
    }
    let staging = state.paths.cache_dir.join("helper-staging");
    {
        let _guard = state.privileged_lock.lock().await;
        state
            .blocking(move |r| privileged::install_bundled(r, &staging))
            .await?;
    }
    Ok(state.refresh_helper().await)
}

#[tauri::command]
pub async fn get_uninstall_plan(state: State<'_, AppState>) -> AppResult<UninstallPlan> {
    let paths = state.paths.clone();
    state
        .blocking(move |r| Ok(uninstall::plan(r, &paths)))
        .await
}

/// Uninstall and quit. `approved` is set by the confirmation dialog.
#[tauri::command]
pub async fn uninstall_app(
    app: AppHandle,
    state: State<'_, AppState>,
    approved: bool,
    remove_data: bool,
) -> AppResult<()> {
    if !approved {
        return Err(AppError::Invalid(
            "uninstalling requires explicit approval".into(),
        ));
    }
    let paths = state.paths.clone();
    state.db.close().await;
    state
        .blocking(move |r| {
            let plan = uninstall::plan(r, &paths);
            uninstall::execute(r, &plan, remove_data)
        })
        .await?;
    app.exit(0);
    Ok(())
}

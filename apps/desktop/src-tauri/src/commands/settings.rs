use tauri::{AppHandle, State};
use wraith_config::Settings;

use crate::errors::AppResult;
use crate::services::monitor;
use crate::state::AppState;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<Settings> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> AppResult<Settings> {
    settings.validate()?;
    settings.save(&state.paths.settings_file())?;
    let provider_changed =
        state.settings.read().await.geolocation_provider != settings.geolocation_provider;
    *state.settings.write().await = settings.clone();
    if provider_changed {
        *state.public_ip.write().await = None;
    }
    monitor::restart(&app).await;
    Ok(settings)
}

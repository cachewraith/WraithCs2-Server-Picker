use tauri::State;
use wraith_database::regions::SnapshotRow;

use crate::errors::AppResult;
use crate::models::{RegionsView, SdrStatus};
use crate::services::sdr;
use crate::state::AppState;

#[tauri::command]
pub async fn get_sdr_status(state: State<'_, AppState>) -> AppResult<SdrStatus> {
    Ok(sdr::status(&state).await)
}

#[tauri::command]
pub async fn refresh_sdr(state: State<'_, AppState>) -> AppResult<SdrStatus> {
    sdr::refresh(&state).await
}

#[tauri::command]
pub async fn get_regions(state: State<'_, AppState>) -> AppResult<RegionsView> {
    sdr::regions_view(&state).await
}

#[tauri::command]
pub async fn list_sdr_snapshots(state: State<'_, AppState>) -> AppResult<Vec<SnapshotRow>> {
    Ok(state.db.list_sdr_snapshots(50).await?)
}

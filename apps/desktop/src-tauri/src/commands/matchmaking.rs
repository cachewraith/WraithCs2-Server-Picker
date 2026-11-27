use tauri::{AppHandle, State};
use wraith_database::profiles::{RegionProfile, RegionProfileUpdate};
use wraith_database::sessions::{MatchSession, NewMatchSession};

use crate::errors::AppResult;
use crate::models::MatchmakingReport;
use crate::services::matchmaking;
use crate::state::AppState;

#[tauri::command]
pub async fn list_region_profiles(state: State<'_, AppState>) -> AppResult<Vec<RegionProfile>> {
    Ok(state.db.list_region_profiles().await?)
}

#[tauri::command]
pub async fn update_region_profile(
    state: State<'_, AppState>,
    id: i64,
    update: RegionProfileUpdate,
) -> AppResult<RegionProfile> {
    Ok(state.db.update_region_profile(id, &update).await?)
}

#[tauri::command]
pub async fn run_matchmaking_diagnostics(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: i64,
) -> AppResult<MatchmakingReport> {
    matchmaking::run(&app, &state, profile_id).await
}

#[tauri::command]
pub async fn record_match_session(
    state: State<'_, AppState>,
    session: NewMatchSession,
) -> AppResult<MatchSession> {
    Ok(state.db.insert_match_session(&session).await?)
}

#[tauri::command]
pub async fn list_match_sessions(state: State<'_, AppState>) -> AppResult<Vec<MatchSession>> {
    Ok(state.db.list_match_sessions(500).await?)
}

#[tauri::command]
pub async fn delete_match_session(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    Ok(state.db.delete_match_session(id).await?)
}

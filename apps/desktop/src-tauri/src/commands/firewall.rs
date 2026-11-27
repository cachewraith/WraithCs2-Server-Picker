use tauri::State;
use wraith_database::firewall::FirewallChange;

use crate::errors::{AppError, AppResult};
use crate::models::{FirewallApplyResult, FirewallInspectView, FirewallPreview, FirewallRequest};
use crate::services::firewall;
use crate::state::AppState;

#[tauri::command]
pub async fn firewall_preview(
    state: State<'_, AppState>,
    request: FirewallRequest,
) -> AppResult<FirewallPreview> {
    firewall::preview(&state, &request).await
}

/// Apply exactly the previewed ruleset. `approved_sha256` comes from the
/// preview the user confirmed.
#[tauri::command]
pub async fn firewall_apply(
    state: State<'_, AppState>,
    request: FirewallRequest,
    approved_sha256: String,
) -> AppResult<FirewallApplyResult> {
    firewall::apply(&state, &request, &approved_sha256).await
}

#[tauri::command]
pub async fn firewall_inspect(state: State<'_, AppState>) -> AppResult<FirewallInspectView> {
    firewall::inspect(&state).await
}

#[tauri::command]
pub async fn firewall_remove(
    state: State<'_, AppState>,
    approved: bool,
) -> AppResult<FirewallApplyResult> {
    if !approved {
        return Err(AppError::Invalid(
            "removing the table requires explicit approval".into(),
        ));
    }
    firewall::remove(&state).await
}

#[tauri::command]
pub async fn firewall_rollback(
    state: State<'_, AppState>,
    approved: bool,
) -> AppResult<FirewallApplyResult> {
    if !approved {
        return Err(AppError::Invalid(
            "rollback requires explicit approval".into(),
        ));
    }
    firewall::rollback(&state).await
}

#[tauri::command]
pub async fn firewall_history(state: State<'_, AppState>) -> AppResult<Vec<FirewallChange>> {
    Ok(state.db.list_firewall_changes(100).await?)
}

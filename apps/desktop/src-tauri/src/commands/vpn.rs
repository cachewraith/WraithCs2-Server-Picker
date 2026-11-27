use tauri::State;
use wraith_core::privileged::WgStatus;
use wraith_database::vpn::{VpnProfile, VpnProfileUpdate};

use crate::errors::AppResult;
use crate::models::{
    ConnectPreview, ConnectResult, ImportVpnRequest, VpnProfileView, VpnVerification,
};
use crate::services::vpn;
use crate::state::AppState;

#[tauri::command]
pub async fn list_vpn_profiles(state: State<'_, AppState>) -> AppResult<Vec<VpnProfileView>> {
    vpn::list(&state).await
}

#[tauri::command]
pub async fn import_vpn_profile(
    state: State<'_, AppState>,
    request: ImportVpnRequest,
) -> AppResult<VpnProfileView> {
    vpn::import(&state, request).await
}

#[tauri::command]
pub async fn update_vpn_profile(
    state: State<'_, AppState>,
    id: i64,
    update: VpnProfileUpdate,
) -> AppResult<VpnProfile> {
    Ok(state.db.update_vpn_profile(id, &update).await?)
}

#[tauri::command]
pub async fn delete_vpn_profile(
    state: State<'_, AppState>,
    id: i64,
    delete_file: bool,
) -> AppResult<()> {
    vpn::delete(&state, id, delete_file).await
}

#[tauri::command]
pub async fn preview_vpn_connect(state: State<'_, AppState>, id: i64) -> AppResult<ConnectPreview> {
    vpn::preview(&state, id).await
}

/// `approved` must be true: set only after the user confirmed the preview dialog.
#[tauri::command]
pub async fn connect_vpn(
    state: State<'_, AppState>,
    id: i64,
    approved: bool,
) -> AppResult<ConnectResult> {
    if !approved {
        return Err(crate::errors::AppError::Invalid(
            "connecting requires explicit approval".into(),
        ));
    }
    vpn::connect(&state, id).await
}

#[tauri::command]
pub async fn disconnect_vpn(
    state: State<'_, AppState>,
    id: i64,
    approved: bool,
) -> AppResult<String> {
    if !approved {
        return Err(crate::errors::AppError::Invalid(
            "disconnecting requires explicit approval".into(),
        ));
    }
    vpn::disconnect(&state, id).await
}

#[tauri::command]
pub async fn verify_vpn(state: State<'_, AppState>, id: i64) -> AppResult<VpnVerification> {
    let p = state.db.vpn_profile(id).await?;
    Ok(vpn::verify(&state, &p).await)
}

#[tauri::command]
pub async fn vpn_peer_status(state: State<'_, AppState>, id: i64) -> AppResult<WgStatus> {
    vpn::peer_status(&state, id).await
}

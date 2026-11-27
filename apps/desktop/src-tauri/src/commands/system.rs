use tauri::State;

use crate::errors::AppResult;
use crate::models::{AppInfo, PublicIpResult, SystemStatus};
use crate::services::{diagnostics, system};
use crate::state::AppState;

#[tauri::command]
pub async fn get_app_info(state: State<'_, AppState>) -> AppResult<AppInfo> {
    let helper = state.refresh_helper().await;
    let (dependencies, userns) = state
        .blocking(|r| {
            let deps = wraith_network::deps::check(r);
            let userns =
                wraith_firewall::NamespacedNftChecker::new(wraith_core::exec::SystemRunner)
                    .available()
                    && r.run(
                        &wraith_core::exec::CommandSpec::new(wraith_core::exec::Tool::Unshare)
                            .args(["--user", "--map-root-user", "--net", "--", "/usr/bin/true"]),
                    )
                    .map(|o| o.success())
                    .unwrap_or(false);
            Ok((deps, userns))
        })
        .await?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        paths: state.paths.clone(),
        helper,
        dependencies,
        userns_available: userns,
        settings_warning: state.settings_warning.clone(),
    })
}

#[tauri::command]
pub async fn get_system_status(state: State<'_, AppState>) -> AppResult<SystemStatus> {
    system::status(&state).await
}

#[tauri::command]
pub async fn get_public_ip(state: State<'_, AppState>, force: bool) -> AppResult<PublicIpResult> {
    diagnostics::public_ip(&state, force).await
}

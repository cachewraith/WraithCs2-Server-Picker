//! WraithCs2-Server-Picker desktop backend.
//!
//! Module layout:
//! * `commands` – Tauri command handlers (thin).
//! * `services` – orchestration of the domain crates.
//! * `models`   – DTOs sent to the frontend.
//! * `state`    – shared application state.
//! * `errors`   – the serializable command error.
//!
//! Startup performs no system modification: it opens the local database,
//! loads cached SDR data and starts the (optional) latency monitor.

pub mod commands;
pub mod errors;
pub mod models;
pub mod services;
pub mod state;

use tauri::Manager;
use tracing_subscriber::EnvFilter;

/// Build and run the application.
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("WRAITHCS2_LOG")
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let state = tauri::async_runtime::block_on(state::AppState::init())
                .map_err(|e| Box::<dyn std::error::Error>::from(format!("startup failed: {e}")))?;
            tracing::info!(data = %state.paths.data_dir.display(), "WraithCs2-Server-Picker started (no firewall or VPN changes are made at startup)");
            app.manage(state);
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                services::monitor::restart(&handle).await;
                let st = handle.state::<state::AppState>();
                services::sdr::refresh_if_stale(&st).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_app_info,
            commands::system::get_system_status,
            commands::system::get_public_ip,
            commands::diagnostics::run_ping,
            commands::diagnostics::run_traceroute,
            commands::diagnostics::run_mtr,
            commands::diagnostics::dns_lookup,
            commands::diagnostics::get_routes,
            commands::diagnostics::route_lookup,
            commands::diagnostics::get_interfaces,
            commands::diagnostics::ping_pops,
            commands::diagnostics::run_quick_diagnostics,
            commands::diagnostics::get_measurements,
            commands::diagnostics::get_latest_report,
            commands::diagnostics::list_reports,
            commands::regions::get_sdr_status,
            commands::regions::refresh_sdr,
            commands::regions::get_regions,
            commands::regions::list_sdr_snapshots,
            commands::vpn::list_vpn_profiles,
            commands::vpn::import_vpn_profile,
            commands::vpn::update_vpn_profile,
            commands::vpn::delete_vpn_profile,
            commands::vpn::preview_vpn_connect,
            commands::vpn::connect_vpn,
            commands::vpn::disconnect_vpn,
            commands::vpn::verify_vpn,
            commands::vpn::vpn_peer_status,
            commands::firewall::firewall_preview,
            commands::firewall::firewall_apply,
            commands::firewall::firewall_inspect,
            commands::firewall::firewall_remove,
            commands::firewall::firewall_rollback,
            commands::firewall::firewall_history,
            commands::matchmaking::list_region_profiles,
            commands::matchmaking::update_region_profile,
            commands::matchmaking::run_matchmaking_diagnostics,
            commands::matchmaking::record_match_session,
            commands::matchmaking::list_match_sessions,
            commands::matchmaking::delete_match_session,
            commands::settings::get_settings,
            commands::settings::update_settings,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        tracing::error!("application error: {e}");
        std::process::exit(1);
    }
}

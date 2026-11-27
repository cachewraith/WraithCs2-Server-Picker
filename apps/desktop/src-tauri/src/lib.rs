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
/// How the binary was asked to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Gui,
    CheckUpdate,
    Update,
}

const HELP: &str = "WraithCs2-Server-Picker — CS2 network diagnostics for Linux

USAGE:
    wraithcs2-desktop                 start the desktop app
    wraithcs2-desktop --check-update  check GitHub Releases for a newer version
    wraithcs2-desktop --update        download, verify and install the latest release
    wraithcs2-desktop --version       print the version
    wraithcs2-desktop --help          print this help
";

/// Build and run the application.
pub fn run() {
    let mode = match std::env::args().nth(1).as_deref() {
        None => Mode::Gui,
        Some("--version" | "-V") => {
            println!(
                "wraithcs2-desktop {} ({})",
                env!("CARGO_PKG_VERSION"),
                services::updater::InstallKind::detect().label()
            );
            return;
        }
        Some("--help" | "-h") => {
            print!("{HELP}");
            return;
        }
        Some("--check-update") => Mode::CheckUpdate,
        Some("--update") => Mode::Update,
        Some(other) => {
            eprintln!("unknown argument {other:?}\n\n{HELP}");
            std::process::exit(2);
        }
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("WRAITHCS2_LOG")
                .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            if mode != Mode::Gui {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let code = cli_update(&handle, mode == Mode::Update).await;
                    handle.exit(code);
                });
                return Ok(());
            }
            let state = tauri::async_runtime::block_on(state::AppState::init())
                .map_err(|e| Box::<dyn std::error::Error>::from(format!("startup failed: {e}")))?;
            tracing::info!(data = %state.paths.data_dir.display(), "WraithCs2-Server-Picker started (no firewall or VPN changes are made at startup)");
            app.manage(state);
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .title("WraithCs2-Server-Picker")
                .inner_size(1360.0, 880.0)
                .min_inner_size(1040.0, 680.0)
                .build()?;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                services::monitor::restart(&handle).await;
                let st = handle.state::<state::AppState>();
                services::sdr::refresh_if_stale(&st).await;
                startup_update_check(&handle).await;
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
            commands::updates::get_update_status,
            commands::updates::check_for_update,
            commands::updates::install_update,
            commands::updates::restart_app,
            commands::updates::install_helper,
            commands::updates::get_uninstall_plan,
            commands::updates::uninstall_app,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        tracing::error!("application error: {e}");
        std::process::exit(1);
    }
}

/// Check for updates in the background when enabled; emits `update:available`.
async fn startup_update_check(app: &tauri::AppHandle) {
    let st = app.state::<state::AppState>();
    if !st.settings.read().await.check_updates_on_startup {
        return;
    }
    let kind = services::updater::InstallKind::detect();
    if !kind.can_self_update() {
        return;
    }
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    match services::updater::check(app, &st.updates).await {
        Ok(Some(update)) => {
            use tauri::Emitter;
            tracing::info!(version = %update.version, "update available");
            let _ = app.emit("update:available", update);
        }
        Ok(None) => tracing::info!("no update available"),
        Err(e) => tracing::warn!("update check failed: {e}"),
    }
}

/// Terminal update flow for `--check-update` / `--update`. Returns the exit code.
async fn cli_update(app: &tauri::AppHandle, install: bool) -> i32 {
    use std::io::Write;
    let kind = services::updater::InstallKind::detect();
    let state = tokio::sync::Mutex::new(services::updater::UpdaterState::default());
    println!(
        "Installed: {} ({})",
        app.package_info().version,
        kind.label()
    );
    let found = match services::updater::check(app, &state).await {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };
    let Some(update) = found else {
        println!("You are on the latest version.");
        return 0;
    };
    println!(
        "Available: {}{}",
        update.version,
        update
            .date
            .as_deref()
            .map(|d| format!(" ({d})"))
            .unwrap_or_default()
    );
    if let Some(notes) = update.notes.as_deref().filter(|n| !n.trim().is_empty()) {
        println!("\n{}\n", notes.trim());
    }
    if !install {
        println!("Run `wraithcs2-desktop --update` or use Settings → Updates to install.");
        return 0;
    }
    if !kind.can_self_update() {
        eprintln!(
            "error: this {} cannot update itself; download a release from {}",
            kind.label(),
            services::updater::RELEASES_URL
        );
        return 1;
    }
    let result = services::updater::install(app, &state, |done, total| {
        match total {
            Some(t) if t > 0 => eprint!(
                "\rDownloading… {:>3}% ({} / {} KiB)",
                done * 100 / t,
                done / 1024,
                t / 1024
            ),
            _ => eprint!("\rDownloading… {} KiB", done / 1024),
        }
        let _ = std::io::stderr().flush();
    })
    .await;
    eprintln!();
    match result {
        Ok(v) => {
            println!(
                "Installed {v} (signature verified). Restart WraithCs2-Server-Picker to use it."
            );
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

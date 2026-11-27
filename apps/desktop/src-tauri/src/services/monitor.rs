//! Background latency monitor (opt-out in Settings). Pings one configured
//! target at a modest interval and emits `monitor:sample` events.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager};
use wraith_database::measurements::NewMeasurement;
use wraith_network::{ping::run_ping, routes};

use crate::models::MonitorSample;
use crate::state::AppState;

/// (Re)start the monitor according to current settings.
pub async fn restart(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut slot = state.monitor.lock().await;
    if let Some(handle) = slot.take() {
        handle.abort();
    }
    let settings = state.settings.read().await.clone();
    if !settings.monitor_enabled {
        return;
    }
    let Ok(target) = wraith_core::validate::parse_ip(&settings.monitor_target) else {
        return;
    };
    let interval = Duration::from_secs(u64::from(settings.monitor_interval_secs.max(15)));
    let app = app.clone();
    *slot = Some(tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let state = app.state::<AppState>();
            let runner = Arc::clone(&state.runner);
            let res = tokio::task::spawn_blocking(move || {
                let egress = routes::route_get(runner.as_ref(), target)
                    .ok()
                    .and_then(|r| r.device);
                run_ping(runner.as_ref(), target, 5, 200).map(|p| (p, egress))
            })
            .await;
            if let Ok(Ok((p, egress))) = res {
                let _ = state
                    .db
                    .insert_measurement(&NewMeasurement {
                        target: &target.to_string(),
                        target_type: "monitor",
                        pop_code: None,
                        stats: &p.stats,
                        interface_name: egress.as_deref(),
                        vpn_profile_id: None,
                    })
                    .await;
                let _ = app.emit(
                    "monitor:sample",
                    MonitorSample {
                        target,
                        stats: p.stats,
                        egress_interface: egress,
                        measured_at: Utc::now(),
                    },
                );
            }
            tokio::time::sleep(interval).await;
        }
    }));
}

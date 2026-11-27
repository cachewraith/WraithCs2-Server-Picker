//! In-app updates via `tauri-plugin-updater`.
//!
//! Releases are published on GitHub with a signed `latest.json`. The plugin
//! verifies every download against the public key in `tauri.conf.json`
//! (minisign) before installing:
//! * AppImage: replaces the AppImage file in place (no root needed if you own it),
//! * `.deb` / `.rpm`: runs `pkexec dpkg -i` / `pkexec rpm -U`.
//!
//! Development and `--no-bundle` builds cannot self-update (the plugin would
//! otherwise try to overwrite the running binary as if it were an AppImage).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_updater::UpdaterExt;

use crate::errors::{AppError, AppResult};

/// How this copy of the app was installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallKind {
    AppImage,
    Deb,
    Rpm,
    Development,
    Unknown,
}

impl InstallKind {
    /// Detect from the marker the Tauri bundler writes into each bundle.
    pub fn detect() -> Self {
        match tauri::utils::platform::bundle_type() {
            Some(BundleType::AppImage) => Self::AppImage,
            Some(BundleType::Deb) => Self::Deb,
            Some(BundleType::Rpm) => Self::Rpm,
            _ if cfg!(debug_assertions) => Self::Development,
            _ => Self::Unknown,
        }
    }

    /// Whether the updater can install releases for this kind.
    pub fn can_self_update(self) -> bool {
        matches!(self, Self::AppImage | Self::Deb | Self::Rpm)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AppImage => "AppImage",
            Self::Deb => "Debian package (.deb)",
            Self::Rpm => "RPM package (.rpm)",
            Self::Development => "development build",
            Self::Unknown => "unpackaged build",
        }
    }
}

/// A release newer than the running version.
#[derive(Debug, Clone, Serialize)]
pub struct AvailableUpdate {
    pub version: String,
    pub current_version: String,
    pub date: Option<String>,
    pub notes: Option<String>,
}

/// Status shown in Settings → Updates.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    pub current_version: &'static str,
    pub install_kind: InstallKind,
    pub install_label: &'static str,
    pub can_self_update: bool,
    /// Why updates cannot be installed from inside the app, if they cannot.
    pub reason: Option<String>,
    pub last_checked: Option<DateTime<Utc>>,
    pub available: Option<AvailableUpdate>,
    pub release_page: &'static str,
}

/// Progress event payload (`update:progress`).
#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub finished: bool,
}

pub const RELEASES_URL: &str = "https://github.com/cachewraith/WraithCs2-Server-Picker/releases";

/// Mutable updater state kept in `AppState`.
#[derive(Default)]
pub struct UpdaterState {
    pub pending: Option<tauri_plugin_updater::Update>,
    pub available: Option<AvailableUpdate>,
    pub last_checked: Option<DateTime<Utc>>,
    pub installing: bool,
}

fn reason(kind: InstallKind) -> Option<String> {
    match kind {
        InstallKind::Development => {
            Some("Development build: update with git pull and ./scripts/dev.sh.".into())
        }
        InstallKind::Unknown => Some(format!(
            "This binary was not installed from a release package. Download the AppImage, .deb or .rpm from {RELEASES_URL}."
        )),
        _ => None,
    }
}

/// Current status (no network).
pub fn status(state: &UpdaterState) -> UpdateStatus {
    let kind = InstallKind::detect();
    UpdateStatus {
        current_version: env!("CARGO_PKG_VERSION"),
        install_kind: kind,
        install_label: kind.label(),
        can_self_update: kind.can_self_update(),
        reason: reason(kind),
        last_checked: state.last_checked,
        available: state.available.clone(),
        release_page: RELEASES_URL,
    }
}

fn map_err(e: tauri_plugin_updater::Error) -> AppError {
    AppError::Unavailable(format!("update failed: {e}"))
}

/// Ask the release endpoint whether a newer version exists.
pub async fn check<R: Runtime>(
    app: &AppHandle<R>,
    state: &tokio::sync::Mutex<UpdaterState>,
) -> AppResult<Option<AvailableUpdate>> {
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(map_err)?;
    let found = updater.check().await.map_err(map_err)?;
    let mut st = state.lock().await;
    st.last_checked = Some(Utc::now());
    st.available = found.as_ref().map(|u| AvailableUpdate {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        date: u.date.map(|d| d.to_string()),
        notes: u.body.clone(),
    });
    st.pending = found;
    Ok(st.available.clone())
}

/// Download, verify and install the pending update. Emits `update:progress`.
pub async fn install<R: Runtime>(
    app: &AppHandle<R>,
    state: &tokio::sync::Mutex<UpdaterState>,
    mut on_progress: impl FnMut(u64, Option<u64>) + Send,
) -> AppResult<String> {
    let kind = InstallKind::detect();
    if !kind.can_self_update() {
        return Err(AppError::Unavailable(reason(kind).unwrap_or_default()));
    }
    let update = {
        let mut st = state.lock().await;
        if st.installing {
            return Err(AppError::Conflict(
                "an update is already being installed".into(),
            ));
        }
        st.installing = true;
        st.pending.take()
    };
    let update = match update {
        Some(u) => Some(u),
        None => {
            let res = check(app, state).await;
            match res {
                Ok(_) => state.lock().await.pending.take(),
                Err(e) => {
                    state.lock().await.installing = false;
                    return Err(e);
                }
            }
        }
    };
    let Some(update) = update else {
        state.lock().await.installing = false;
        return Err(AppError::NotFound("no update available".into()));
    };
    let version = update.version.clone();
    let downloaded = AtomicU64::new(0);
    let last_emit = AtomicU64::new(0);
    let app2 = app.clone();
    let result = update
        .download_and_install(
            |chunk, total| {
                let now = downloaded.fetch_add(chunk as u64, Ordering::Relaxed) + chunk as u64;
                // Throttle events to roughly every 256 KiB.
                if now - last_emit.load(Ordering::Relaxed) >= 256 * 1024 || total == Some(now) {
                    last_emit.store(now, Ordering::Relaxed);
                    on_progress(now, total);
                    let _ = app2.emit(
                        "update:progress",
                        UpdateProgress {
                            downloaded: now,
                            total,
                            finished: false,
                        },
                    );
                }
            },
            || {
                let _ = app2.emit(
                    "update:progress",
                    UpdateProgress {
                        downloaded: 0,
                        total: None,
                        finished: true,
                    },
                );
            },
        )
        .await
        .map_err(map_err);
    let mut st = state.lock().await;
    st.installing = false;
    if result.is_ok() {
        st.available = None;
    }
    result.map(|()| version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builds_cannot_self_update() {
        // `cargo test` binaries carry no bundle marker.
        let kind = InstallKind::detect();
        assert!(matches!(
            kind,
            InstallKind::Development | InstallKind::Unknown
        ));
        assert!(!kind.can_self_update());
        assert!(reason(kind).is_some());
        for k in [InstallKind::AppImage, InstallKind::Deb, InstallKind::Rpm] {
            assert!(k.can_self_update());
            assert!(reason(k).is_none());
        }
    }
}

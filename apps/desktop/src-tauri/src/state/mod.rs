//! Shared application state managed by Tauri.

use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use tokio::sync::{Mutex, RwLock};
use wraith_config::{AppPaths, Settings};
use wraith_core::exec::{CommandRunner, SystemRunner};
use wraith_database::Database;
use wraith_network::publicip::PublicIpInfo;
use wraith_sdr::{SdrConfig, SdrDiff, SdrSnapshot};

use crate::errors::{AppError, AppResult};
use crate::services::privileged::{self, HelperInfo};
use crate::services::updater::UpdaterState;

/// SDR data currently loaded in memory.
pub struct LoadedSdr {
    pub source_url: String,
    pub fetched_at: DateTime<Utc>,
    pub sha256: String,
    pub config: SdrConfig,
    pub from_cache: bool,
}

impl LoadedSdr {
    pub fn from_snapshot(s: &SdrSnapshot, config: SdrConfig, from_cache: bool) -> Self {
        Self {
            source_url: s.source_url.clone(),
            fetched_at: s.fetched_at,
            sha256: s.sha256.clone(),
            config,
            from_cache,
        }
    }
}

/// Cached public IP lookup.
#[derive(Clone)]
pub struct CachedPublicIp {
    pub info: PublicIpInfo,
    pub fetched_at: DateTime<Utc>,
    pub at: Instant,
}

/// Everything commands need.
pub struct AppState {
    pub paths: AppPaths,
    pub db: Database,
    pub settings: RwLock<Settings>,
    pub settings_warning: Option<String>,
    pub http: reqwest::Client,
    pub runner: Arc<dyn CommandRunner>,
    pub helper: RwLock<HelperInfo>,
    pub sdr: RwLock<Option<LoadedSdr>>,
    pub sdr_last_error: RwLock<Option<String>>,
    pub sdr_last_diff: RwLock<Option<SdrDiff>>,
    pub public_ip: RwLock<Option<CachedPublicIp>>,
    pub monitor: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    pub last_pop_sweep: Mutex<Option<Instant>>,
    /// Serializes privileged operations so only one auth prompt is shown at a time.
    pub privileged_lock: Mutex<()>,
    pub updates: Mutex<UpdaterState>,
}

/// Detect the helper together with the polkit agent and a distro-specific hint.
pub fn detect_helper(runner: &dyn CommandRunner) -> HelperInfo {
    let agent = wraith_network::processes::find_polkit_agent(std::path::Path::new("/proc"));
    let hint = agent.is_none().then(|| {
        wraith_core::distro::Distro::detect()
            .polkit_agent_hint(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
    });
    privileged::discover(runner, agent, hint)
}

impl AppState {
    /// Initialise directories, settings, database and cached SDR data.
    /// Performs no network access and no system modification.
    pub async fn init() -> AppResult<Self> {
        let paths = AppPaths::discover()?;
        paths.ensure()?;
        let (settings, settings_warning) = Settings::load(&paths.settings_file())?;
        let db = Database::open(&paths.database_file()).await?;
        let http = wraith_network::publicip::http_client()?;
        let runner: Arc<dyn CommandRunner> = Arc::new(SystemRunner);
        let helper = detect_helper(runner.as_ref());

        let sdr = match wraith_sdr::load_cache(&paths.sdr_cache_file()) {
            Ok(Some((snap, cfg))) => Some(LoadedSdr::from_snapshot(&snap, cfg, true)),
            Ok(None) => None,
            Err(e) => {
                tracing::warn!("ignoring unreadable SDR cache: {e}");
                None
            }
        };

        Ok(Self {
            paths,
            db,
            settings: RwLock::new(settings),
            settings_warning,
            http,
            runner,
            helper: RwLock::new(helper),
            sdr: RwLock::new(sdr),
            sdr_last_error: RwLock::new(None),
            sdr_last_diff: RwLock::new(None),
            public_ip: RwLock::new(None),
            monitor: Mutex::new(None),
            last_pop_sweep: Mutex::new(None),
            privileged_lock: Mutex::new(()),
            updates: Mutex::new(UpdaterState::default()),
        })
    }

    /// Run a blocking closure with the command runner on the blocking pool.
    pub async fn blocking<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&dyn CommandRunner) -> AppResult<T> + Send + 'static,
    {
        let runner = Arc::clone(&self.runner);
        tokio::task::spawn_blocking(move || f(runner.as_ref()))
            .await
            .map_err(AppError::from)?
    }

    /// Re-detect helper / polkit agent (the user may have started one).
    pub async fn refresh_helper(&self) -> HelperInfo {
        let runner = Arc::clone(&self.runner);
        let info = tokio::task::spawn_blocking(move || detect_helper(runner.as_ref()))
            .await
            .unwrap_or_else(|_| HelperInfo {
                problem: Some("detection failed".into()),
                ..HelperInfo::default()
            });
        *self.helper.write().await = info.clone();
        info
    }

    /// Execute a privileged action (serialized; blocks for authentication).
    pub async fn privileged(
        &self,
        action: wraith_core::privileged::PrivilegedAction,
    ) -> AppResult<serde_json::Value> {
        let _guard = self.privileged_lock.lock().await;
        let info = self.refresh_helper().await;
        if info.path.is_none() || info.outdated {
            return Err(AppError::Privileged(
                info.problem
                    .unwrap_or_else(|| "privileged helper unavailable".into()),
            ));
        }
        self.blocking(move |r| privileged::call(r, &info, action))
            .await
    }
}

//! Application settings and filesystem locations.
//!
//! Settings live in `$XDG_CONFIG_HOME/wraithcs2/settings.json`; data (SQLite
//! database, imported WireGuard profiles, SDR cache) in
//! `$XDG_DATA_HOME/wraithcs2/`. Everything is local; nothing is uploaded.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wraith_core::geo::CountryCode;
use wraith_core::validate::parse_ip;

/// Errors from the configuration layer.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("could not determine the home directory")]
    NoHome,
    #[error("i/o error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid setting: {0}")]
    Invalid(String),
}

/// Convenience alias.
pub type ConfigResult<T> = Result<T, ConfigError>;

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> ConfigError + '_ {
    move |source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Where the application keeps its files.
#[derive(Debug, Clone, Serialize)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Resolve XDG directories (honours `WRAITHCS2_HOME` for tests/portable use).
    pub fn discover() -> ConfigResult<Self> {
        if let Some(root) = std::env::var_os("WRAITHCS2_HOME") {
            let root = PathBuf::from(root);
            return Ok(Self::rooted(&root));
        }
        let dirs =
            directories::ProjectDirs::from("", "", "wraithcs2").ok_or(ConfigError::NoHome)?;
        Ok(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_dir().to_path_buf(),
            cache_dir: dirs.cache_dir().to_path_buf(),
        })
    }

    /// All directories below one root.
    pub fn rooted(root: &Path) -> Self {
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
        }
    }

    /// Create the directories with mode 0700.
    pub fn ensure(&self) -> ConfigResult<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.profiles_dir(),
        ] {
            fs::create_dir_all(dir).map_err(io(dir))?;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(io(dir))?;
        }
        Ok(())
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }
    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("wraithcs2.sqlite3")
    }
    /// Imported WireGuard profiles (`<iface>.conf`, mode 0600).
    pub fn profiles_dir(&self) -> PathBuf {
        self.data_dir.join("wireguard")
    }
    pub fn sdr_cache_file(&self) -> PathBuf {
        self.cache_dir.join("sdr-config-730.json")
    }
}

/// Supported IP geolocation services. All are queried over HTTPS, only on
/// user action or when explicitly enabled, and return *estimates*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeoProvider {
    Ipinfo,
    IfconfigCo,
    IpapiCo,
}

impl GeoProvider {
    pub fn url(self) -> &'static str {
        match self {
            Self::Ipinfo => "https://ipinfo.io/json",
            Self::IfconfigCo => "https://ifconfig.co/json",
            Self::IpapiCo => "https://ipapi.co/json/",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ipinfo => "ipinfo.io",
            Self::IfconfigCo => "ifconfig.co",
            Self::IpapiCo => "ipapi.co",
        }
    }
}

/// User-configurable settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub geolocation_provider: GeoProvider,
    /// Query the geolocation provider when the dashboard opens.
    pub check_public_ip_on_startup: bool,
    /// Background latency monitor.
    pub monitor_enabled: bool,
    pub monitor_interval_secs: u32,
    pub monitor_target: String,
    /// Echo requests per ping test.
    pub ping_count: u32,
    /// When true, firewall "apply" only renders and validates; nothing changes.
    pub firewall_dry_run: bool,
    /// Country the matchmaking diagnostics evaluate against (ISO alpha-2).
    pub target_country: String,
    /// Selected matchmaking profile.
    pub active_profile_id: Option<i64>,
    /// Refresh the SDR config automatically when older than this (0 = manual).
    pub sdr_refresh_hours: u32,
    /// Ask GitHub Releases for a newer version when the app starts.
    pub check_updates_on_startup: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            geolocation_provider: GeoProvider::Ipinfo,
            check_public_ip_on_startup: true,
            monitor_enabled: true,
            monitor_interval_secs: 60,
            monitor_target: "1.1.1.1".into(),
            ping_count: 10,
            firewall_dry_run: true,
            target_country: "RU".into(),
            active_profile_id: None,
            sdr_refresh_hours: 24,
            check_updates_on_startup: true,
        }
    }
}

impl Settings {
    /// Reject invalid values (used for updates coming from the UI).
    pub fn validate(&self) -> ConfigResult<()> {
        if !(15..=3600).contains(&self.monitor_interval_secs) {
            return Err(ConfigError::Invalid(
                "monitor interval must be between 15 and 3600 seconds".into(),
            ));
        }
        if !(3..=50).contains(&self.ping_count) {
            return Err(ConfigError::Invalid(
                "ping count must be between 3 and 50".into(),
            ));
        }
        if self.sdr_refresh_hours > 24 * 30 {
            return Err(ConfigError::Invalid(
                "SDR refresh interval must be at most 720 hours".into(),
            ));
        }
        parse_ip(&self.monitor_target).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        CountryCode::parse(&self.target_country)
            .map_err(|e| ConfigError::Invalid(e.to_string()))?;
        Ok(())
    }

    /// Load settings. A missing file yields defaults. A corrupt or invalid file
    /// is preserved as `settings.json.invalid` (never silently discarded) and
    /// defaults are used.
    pub fn load(path: &Path) -> ConfigResult<(Self, Option<String>)> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((Self::default(), None));
            }
            Err(e) => {
                return Err(ConfigError::Io {
                    path: path.to_path_buf(),
                    source: e,
                });
            }
        };
        let parsed: Result<Self, String> = serde_json::from_str::<Self>(&text)
            .map_err(|e| e.to_string())
            .and_then(|s| s.validate().map(|_| s).map_err(|e| e.to_string()));
        match parsed {
            Ok(s) => Ok((s, None)),
            Err(reason) => {
                let backup = path.with_extension("json.invalid");
                fs::rename(path, &backup).map_err(io(path))?;
                let warning = format!(
                    "settings file was invalid ({reason}); kept a copy at {} and loaded defaults",
                    backup.display()
                );
                tracing::warn!("{warning}");
                Ok((Self::default(), Some(warning)))
            }
        }
    }

    /// Validate and save atomically (write to a temp file, then rename), 0600.
    pub fn save(&self, path: &Path) -> ConfigResult<()> {
        self.validate()?;
        let dir = path
            .parent()
            .ok_or_else(|| ConfigError::Invalid("settings path has no parent".into()))?;
        fs::create_dir_all(dir).map_err(io(dir))?;
        let tmp = path.with_extension("json.tmp");
        let _ = fs::remove_file(&tmp);
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(io(&tmp))?;
        let json =
            serde_json::to_vec_pretty(self).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        f.write_all(&json).map_err(io(&tmp))?;
        f.sync_all().map_err(io(&tmp))?;
        fs::rename(&tmp, path).map_err(io(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_conservative() {
        let s = Settings::default();
        assert!(s.validate().is_ok());
        assert!(s.firewall_dry_run, "firewall must default to dry-run");
        assert_eq!(s.target_country, "RU");
    }

    #[test]
    fn roundtrip_and_permissions() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let path = tmp.path().join("settings.json");
        let s = Settings {
            ping_count: 20,
            ..Settings::default()
        };
        assert!(s.save(&path).is_ok());
        let (loaded, warn) = Settings::load(&path).unwrap_or_default_pair();
        assert_eq!(loaded.ping_count, 20);
        assert!(warn.is_none());
        let mode = fs::metadata(&path)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0);
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn corrupt_file_is_preserved() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let path = tmp.path().join("settings.json");
        fs::write(&path, "{ not json").ok();
        let (loaded, warn) = Settings::load(&path).unwrap_or_default_pair();
        assert_eq!(loaded, Settings::default());
        assert!(warn.is_some());
        assert!(tmp.path().join("settings.json.invalid").exists());
    }

    #[test]
    fn invalid_values_rejected() {
        let s = Settings {
            monitor_target: "1.1.1.1; reboot".into(),
            ..Settings::default()
        };
        assert!(s.validate().is_err());
        let s = Settings {
            monitor_interval_secs: 1,
            ..Settings::default()
        };
        assert!(s.validate().is_err());
        let s = Settings {
            target_country: "RUS".into(),
            ..Settings::default()
        };
        assert!(s.validate().is_err());
        // unknown provider in JSON is rejected
        assert!(serde_json::from_str::<Settings>(r#"{"geolocation_provider":"evil"}"#).is_err());
        // partial JSON fills defaults
        let partial: Settings = serde_json::from_str(r#"{"ping_count": 5}"#).unwrap_or_default();
        assert_eq!(partial.ping_count, 5);
        assert_eq!(partial.monitor_target, "1.1.1.1");
    }

    trait OrDefaultPair {
        fn unwrap_or_default_pair(self) -> (Settings, Option<String>);
    }
    impl OrDefaultPair for ConfigResult<(Settings, Option<String>)> {
        fn unwrap_or_default_pair(self) -> (Settings, Option<String>) {
            self.unwrap_or_else(|_| {
                (
                    Settings {
                        ping_count: 0,
                        ..Settings::default()
                    },
                    Some("error".into()),
                )
            })
        }
    }
}

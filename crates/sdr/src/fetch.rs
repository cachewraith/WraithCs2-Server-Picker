//! Retrieval and on-disk caching of the SDR configuration.

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::{SdrConfig, parse_sdr_config};
use crate::{SdrError, SdrResult};

/// Official endpoint for CS2 (app id 730).
pub const SDR_CONFIG_URL: &str =
    "https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=730";
/// Responses larger than this are rejected.
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// A retrieved configuration with provenance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdrSnapshot {
    pub source_url: String,
    pub fetched_at: DateTime<Utc>,
    /// SHA-256 of the raw body, used to detect changes.
    pub sha256: String,
    /// Raw response body exactly as received.
    pub body: String,
}

impl SdrSnapshot {
    /// Build from a body, computing the hash.
    pub fn new(source_url: &str, body: String, fetched_at: DateTime<Utc>) -> Self {
        let sha256 = hex::encode(Sha256::digest(body.as_bytes()));
        Self {
            source_url: source_url.to_owned(),
            fetched_at,
            sha256,
            body,
        }
    }

    /// Parse the body.
    pub fn parse(&self) -> SdrResult<SdrConfig> {
        parse_sdr_config(&self.body)
    }
}

/// Download the configuration. The body is parsed before being returned so a
/// broken response never replaces a good cache.
pub async fn fetch_sdr_config(
    client: &reqwest::Client,
    url: &str,
) -> SdrResult<(SdrSnapshot, SdrConfig)> {
    let mut resp = client
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| SdrError::Unavailable(e.to_string()))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(SdrError::Unavailable(format!("HTTP {status}")));
    }
    if resp
        .content_length()
        .is_some_and(|l| l > MAX_RESPONSE_BYTES as u64)
    {
        return Err(SdrError::Malformed("response too large".into()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| SdrError::Unavailable(e.to_string()))?
    {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(SdrError::Malformed("response too large".into()));
        }
        body.extend_from_slice(&chunk);
    }
    let body =
        String::from_utf8(body).map_err(|_| SdrError::Malformed("response is not UTF-8".into()))?;
    let snapshot = SdrSnapshot::new(url, body, Utc::now());
    let config = snapshot.parse()?;
    if config.success == Some(false) {
        return Err(SdrError::Unavailable("Steam reported success=false".into()));
    }
    Ok((snapshot, config))
}

/// Write the cache atomically.
pub fn save_cache(path: &Path, snapshot: &SdrSnapshot) -> SdrResult<()> {
    let json = serde_json::to_vec(snapshot).map_err(|e| SdrError::Cache(e.to_string()))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| SdrError::Cache(e.to_string()))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| SdrError::Cache(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| SdrError::Cache(e.to_string()))
}

/// Load and parse the cache, `Ok(None)` when absent.
pub fn load_cache(path: &Path) -> SdrResult<Option<(SdrSnapshot, SdrConfig)>> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(SdrError::Cache(e.to_string())),
    };
    let snapshot: SdrSnapshot =
        serde_json::from_str(&text).map_err(|e| SdrError::Cache(format!("corrupt cache: {e}")))?;
    let config = snapshot.parse()?;
    Ok(Some((snapshot, config)))
}

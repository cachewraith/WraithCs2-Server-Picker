//! `vpn_profiles` repository. Holds metadata only; never key material.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{Database, DbError, DbResult, check_len, now};

/// Stored VPN profile metadata.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct VpnProfile {
    pub id: i64,
    pub name: String,
    pub provider: Option<String>,
    pub endpoint: Option<String>,
    pub interface_name: String,
    pub config_path: String,
    pub expected_country: Option<String>,
    pub notes: Option<String>,
    pub last_exit_ip: Option<String>,
    pub last_exit_country: Option<String>,
    pub last_connected_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Fields for a new profile.
#[derive(Debug, Clone)]
pub struct NewVpnProfile<'a> {
    pub name: &'a str,
    pub provider: Option<&'a str>,
    pub endpoint: Option<&'a str>,
    pub interface_name: &'a str,
    pub config_path: &'a str,
    pub expected_country: Option<&'a str>,
    pub notes: Option<&'a str>,
}

/// Editable metadata.
#[derive(Debug, Clone, Deserialize)]
pub struct VpnProfileUpdate {
    pub name: String,
    pub provider: Option<String>,
    pub expected_country: Option<String>,
    pub notes: Option<String>,
}

fn validate(
    name: &str,
    provider: Option<&str>,
    country: Option<&str>,
    notes: Option<&str>,
) -> DbResult<()> {
    if name.trim().is_empty() {
        return Err(DbError::Invalid("name must not be empty".into()));
    }
    check_len("name", Some(name), 64)?;
    check_len("provider", provider, 64)?;
    check_len("notes", notes, 2000)?;
    if let Some(c) = country {
        wraith_core::geo::CountryCode::parse(c).map_err(|e| DbError::Invalid(e.to_string()))?;
    }
    Ok(())
}

impl Database {
    /// Insert a profile.
    pub async fn insert_vpn_profile(&self, p: &NewVpnProfile<'_>) -> DbResult<VpnProfile> {
        validate(p.name, p.provider, p.expected_country, p.notes)?;
        let ts = now();
        let id = sqlx::query(
            "INSERT INTO vpn_profiles (name, provider, endpoint, interface_name, config_path, expected_country, notes, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(p.name.trim())
        .bind(p.provider)
        .bind(p.endpoint)
        .bind(p.interface_name)
        .bind(p.config_path)
        .bind(p.expected_country.map(str::to_ascii_uppercase))
        .bind(p.notes)
        .bind(ts)
        .bind(ts)
        .execute(self.pool())
        .await?
        .last_insert_rowid();
        self.vpn_profile(id).await
    }

    /// Fetch one profile.
    pub async fn vpn_profile(&self, id: i64) -> DbResult<VpnProfile> {
        sqlx::query_as("SELECT * FROM vpn_profiles WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or_else(|| DbError::NotFound(format!("VPN profile {id}")))
    }

    /// All profiles ordered by name.
    pub async fn list_vpn_profiles(&self) -> DbResult<Vec<VpnProfile>> {
        Ok(
            sqlx::query_as("SELECT * FROM vpn_profiles ORDER BY name COLLATE NOCASE")
                .fetch_all(self.pool())
                .await?,
        )
    }

    /// Update editable metadata.
    pub async fn update_vpn_profile(&self, id: i64, u: &VpnProfileUpdate) -> DbResult<VpnProfile> {
        validate(
            &u.name,
            u.provider.as_deref(),
            u.expected_country.as_deref(),
            u.notes.as_deref(),
        )?;
        let n = sqlx::query("UPDATE vpn_profiles SET name = ?, provider = ?, expected_country = ?, notes = ?, updated_at = ? WHERE id = ?")
            .bind(u.name.trim())
            .bind(u.provider.as_deref().filter(|s| !s.is_empty()))
            .bind(u.expected_country.as_deref().filter(|s| !s.is_empty()).map(str::to_ascii_uppercase))
            .bind(u.notes.as_deref().filter(|s| !s.is_empty()))
            .bind(now())
            .bind(id)
            .execute(self.pool())
            .await?
            .rows_affected();
        if n == 0 {
            return Err(DbError::NotFound(format!("VPN profile {id}")));
        }
        self.vpn_profile(id).await
    }

    /// Record the exit IP observed after connecting.
    pub async fn record_vpn_exit(&self, id: i64, ip: &str, country: Option<&str>) -> DbResult<()> {
        sqlx::query("UPDATE vpn_profiles SET last_exit_ip = ?, last_exit_country = ?, last_connected_at = ?, updated_at = ? WHERE id = ?")
            .bind(ip)
            .bind(country)
            .bind(now())
            .bind(now())
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Delete profile metadata (the caller decides about the file).
    pub async fn delete_vpn_profile(&self, id: i64) -> DbResult<()> {
        let n = sqlx::query("DELETE FROM vpn_profiles WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?
            .rows_affected();
        if n == 0 {
            Err(DbError::NotFound(format!("VPN profile {id}")))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new<'a>(name: &'a str, iface: &'a str, path: &'a str) -> NewVpnProfile<'a> {
        NewVpnProfile {
            name,
            provider: Some("Example"),
            endpoint: Some("203.0.113.10:51820"),
            interface_name: iface,
            config_path: path,
            expected_country: Some("ru"),
            notes: None,
        }
    }

    #[tokio::test]
    async fn crud() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let p = db
            .insert_vpn_profile(&new("Moscow", "wraith-ru", "/x/wraith-ru.conf"))
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.expected_country.as_deref(), Some("RU"));
        assert!(
            db.insert_vpn_profile(&new("Moscow", "other", "/x/other.conf"))
                .await
                .is_err(),
            "unique name"
        );
        assert!(
            db.insert_vpn_profile(&new("Other", "wraith-ru", "/x/y.conf"))
                .await
                .is_err(),
            "unique interface"
        );
        let u = VpnProfileUpdate {
            name: "Moscow 2".into(),
            provider: None,
            expected_country: Some("RUS".into()),
            notes: None,
        };
        assert!(
            db.update_vpn_profile(p.id, &u).await.is_err(),
            "invalid country rejected"
        );
        let u = VpnProfileUpdate {
            expected_country: Some("ru".into()),
            ..u
        };
        assert_eq!(
            db.update_vpn_profile(p.id, &u)
                .await
                .map(|p| p.name)
                .ok()
                .as_deref(),
            Some("Moscow 2")
        );
        assert!(
            db.record_vpn_exit(p.id, "203.0.113.20", Some("RU"))
                .await
                .is_ok()
        );
        assert_eq!(
            db.list_vpn_profiles().await.map(|l| l.len()).unwrap_or(0),
            1
        );
        assert!(db.delete_vpn_profile(p.id).await.is_ok());
        assert!(matches!(
            db.vpn_profile(p.id).await,
            Err(DbError::NotFound(_))
        ));
    }
}

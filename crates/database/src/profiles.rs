//! `region_profiles` repository (matchmaking profiles).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{Database, DbError, DbResult, check_len, now};

/// A matchmaking profile row.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct RegionProfile {
    pub id: i64,
    pub name: String,
    pub country_code: Option<String>,
    pub city: Option<String>,
    pub profile_type: String,
    pub vpn_profile_id: Option<i64>,
    /// JSON array of POP codes.
    pub blocked_pops: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl RegionProfile {
    /// Decoded `blocked_pops`.
    pub fn blocked_pop_codes(&self) -> Vec<String> {
        serde_json::from_str(&self.blocked_pops).unwrap_or_default()
    }
}

/// Editable fields.
#[derive(Debug, Clone, Deserialize)]
pub struct RegionProfileUpdate {
    pub country_code: Option<String>,
    pub vpn_profile_id: Option<i64>,
    pub blocked_pops: Vec<String>,
    pub notes: Option<String>,
}

const PROFILE_TYPES: [&str; 4] = ["direct", "russia_vpn", "custom_vpn", "diagnostic"];

impl Database {
    /// All profiles in creation order.
    pub async fn list_region_profiles(&self) -> DbResult<Vec<RegionProfile>> {
        Ok(sqlx::query_as("SELECT * FROM region_profiles ORDER BY id")
            .fetch_all(self.pool())
            .await?)
    }

    /// One profile.
    pub async fn region_profile(&self, id: i64) -> DbResult<RegionProfile> {
        sqlx::query_as("SELECT * FROM region_profiles WHERE id = ?")
            .bind(id)
            .fetch_optional(self.pool())
            .await?
            .ok_or_else(|| DbError::NotFound(format!("profile {id}")))
    }

    /// Create a profile.
    pub async fn create_region_profile(
        &self,
        name: &str,
        profile_type: &str,
        country_code: Option<&str>,
    ) -> DbResult<RegionProfile> {
        if !PROFILE_TYPES.contains(&profile_type) {
            return Err(DbError::Invalid(format!(
                "unknown profile type {profile_type:?}"
            )));
        }
        check_len("name", Some(name), 64)?;
        if let Some(c) = country_code {
            wraith_core::geo::CountryCode::parse(c).map_err(|e| DbError::Invalid(e.to_string()))?;
        }
        let ts = now();
        let id = sqlx::query("INSERT INTO region_profiles (name, country_code, profile_type, created_at, updated_at) VALUES (?, ?, ?, ?, ?)")
            .bind(name.trim())
            .bind(country_code.map(str::to_ascii_uppercase))
            .bind(profile_type)
            .bind(ts)
            .bind(ts)
            .execute(self.pool())
            .await?
            .last_insert_rowid();
        self.region_profile(id).await
    }

    /// Update a profile.
    pub async fn update_region_profile(
        &self,
        id: i64,
        u: &RegionProfileUpdate,
    ) -> DbResult<RegionProfile> {
        check_len("notes", u.notes.as_deref(), 2000)?;
        if let Some(c) = u.country_code.as_deref().filter(|c| !c.is_empty()) {
            wraith_core::geo::CountryCode::parse(c).map_err(|e| DbError::Invalid(e.to_string()))?;
        }
        if u.blocked_pops.len() > 128
            || u.blocked_pops.iter().any(|c| {
                c.is_empty()
                    || c.len() > 16
                    || !c
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
        {
            return Err(DbError::Invalid("invalid POP code list".into()));
        }
        let blocked =
            serde_json::to_string(&u.blocked_pops).map_err(|e| DbError::Invalid(e.to_string()))?;
        let n = sqlx::query("UPDATE region_profiles SET country_code = ?, vpn_profile_id = ?, blocked_pops = ?, notes = ?, updated_at = ? WHERE id = ?")
            .bind(u.country_code.as_deref().filter(|c| !c.is_empty()).map(str::to_ascii_uppercase))
            .bind(u.vpn_profile_id)
            .bind(blocked)
            .bind(u.notes.as_deref().filter(|s| !s.is_empty()))
            .bind(now())
            .bind(id)
            .execute(self.pool())
            .await?
            .rows_affected();
        if n == 0 {
            return Err(DbError::NotFound(format!("profile {id}")));
        }
        self.region_profile(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn defaults_and_update() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let list = db.list_region_profiles().await.unwrap_or_default();
        let ru = list
            .iter()
            .find(|p| p.profile_type == "russia_vpn")
            .cloned()
            .unwrap_or_else(|| panic!("seed missing"));
        assert_eq!(ru.country_code.as_deref(), Some("RU"));
        let u = RegionProfileUpdate {
            country_code: Some("ru".into()),
            vpn_profile_id: None,
            blocked_pops: vec!["sgp".into(), "hkg".into()],
            notes: None,
        };
        let updated = db
            .update_region_profile(ru.id, &u)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            updated.blocked_pop_codes(),
            vec!["sgp".to_string(), "hkg".to_string()]
        );
        let bad = RegionProfileUpdate {
            blocked_pops: vec!["sgp'; DROP TABLE x;--".into()],
            ..u
        };
        assert!(db.update_region_profile(ru.id, &bad).await.is_err());
        // FK: unknown VPN profile id is rejected.
        let bad_fk = RegionProfileUpdate {
            country_code: None,
            vpn_profile_id: Some(999),
            blocked_pops: vec![],
            notes: None,
        };
        assert!(db.update_region_profile(ru.id, &bad_fk).await.is_err());
        assert!(db.create_region_profile("X", "hacker", None).await.is_err());
        assert!(
            db.create_region_profile("Finland", "custom_vpn", Some("fi"))
                .await
                .is_ok()
        );
    }
}

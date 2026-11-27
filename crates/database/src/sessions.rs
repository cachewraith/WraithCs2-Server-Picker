//! `matchmaking_sessions` repository (manual match verification records).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{Database, DbError, DbResult, check_len, now};

/// Stored session.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct MatchSession {
    pub id: i64,
    pub mode: String,
    pub vpn_profile_id: Option<i64>,
    pub public_ip_country: Option<String>,
    pub server_country: Option<String>,
    pub server_location: Option<String>,
    pub server_ip: Option<String>,
    pub relay_pop: Option<String>,
    pub ping_ms: Option<f64>,
    pub packet_loss: Option<f64>,
    pub result: String,
    pub notes: Option<String>,
    pub played_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

/// Input from the verification form.
#[derive(Debug, Clone, Deserialize)]
pub struct NewMatchSession {
    pub mode: String,
    pub vpn_profile_id: Option<i64>,
    pub public_ip_country: Option<String>,
    pub server_country: Option<String>,
    pub server_location: Option<String>,
    pub server_ip: Option<String>,
    pub relay_pop: Option<String>,
    pub ping_ms: Option<f64>,
    pub packet_loss: Option<f64>,
    pub result: String,
    pub notes: Option<String>,
    pub played_at: DateTime<Utc>,
}

const MODES: [&str; 6] = [
    "premier",
    "competitive",
    "wingman",
    "casual",
    "deathmatch",
    "other",
];
const RESULTS: [&str; 4] = [
    "russian_server",
    "other_server",
    "unknown",
    "failed_to_queue",
];

fn blank_to_none(v: &Option<String>) -> Option<&str> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl NewMatchSession {
    fn validate(&self) -> DbResult<()> {
        if !MODES.contains(&self.mode.as_str()) {
            return Err(DbError::Invalid("unknown matchmaking mode".into()));
        }
        if !RESULTS.contains(&self.result.as_str()) {
            return Err(DbError::Invalid("unknown result".into()));
        }
        for (name, v) in [
            ("public IP country", &self.public_ip_country),
            ("server country", &self.server_country),
        ] {
            if let Some(c) = blank_to_none(v) {
                wraith_core::geo::CountryCode::parse(c)
                    .map_err(|_| DbError::Invalid(format!("{name} must be a two-letter code")))?;
            }
        }
        if let Some(ip) = blank_to_none(&self.server_ip) {
            wraith_core::validate::parse_ip(ip).map_err(|e| DbError::Invalid(e.to_string()))?;
        }
        if self.ping_ms.is_some_and(|p| !(0.0..=10_000.0).contains(&p)) {
            return Err(DbError::Invalid(
                "ping must be between 0 and 10000 ms".into(),
            ));
        }
        if self
            .packet_loss
            .is_some_and(|p| !(0.0..=100.0).contains(&p))
        {
            return Err(DbError::Invalid(
                "packet loss must be between 0 and 100 %".into(),
            ));
        }
        // Claiming a Russian server requires a Russian server country.
        if self.result == "russian_server"
            && blank_to_none(&self.server_country)
                .map(str::to_ascii_uppercase)
                .as_deref()
                != Some("RU")
        {
            return Err(DbError::Invalid("result 'Russian server' requires server country RU; use 'unknown' if the location is not confirmed".into()));
        }
        check_len("server location", self.server_location.as_deref(), 120)?;
        check_len("relay POP", self.relay_pop.as_deref(), 16)?;
        check_len("notes", self.notes.as_deref(), 2000)
    }
}

impl Database {
    /// Record a session.
    pub async fn insert_match_session(&self, s: &NewMatchSession) -> DbResult<MatchSession> {
        s.validate()?;
        let id = sqlx::query(
            "INSERT INTO matchmaking_sessions (mode, vpn_profile_id, public_ip_country, server_country, server_location, server_ip, relay_pop,
                ping_ms, packet_loss, result, notes, played_at, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&s.mode)
        .bind(s.vpn_profile_id)
        .bind(blank_to_none(&s.public_ip_country).map(str::to_ascii_uppercase))
        .bind(blank_to_none(&s.server_country).map(str::to_ascii_uppercase))
        .bind(blank_to_none(&s.server_location))
        .bind(blank_to_none(&s.server_ip))
        .bind(blank_to_none(&s.relay_pop))
        .bind(s.ping_ms)
        .bind(s.packet_loss)
        .bind(&s.result)
        .bind(blank_to_none(&s.notes))
        .bind(s.played_at)
        .bind(now())
        .execute(self.pool())
        .await?
        .last_insert_rowid();
        sqlx::query_as("SELECT * FROM matchmaking_sessions WHERE id = ?")
            .bind(id)
            .fetch_one(self.pool())
            .await
            .map_err(Into::into)
    }

    /// History, newest first.
    pub async fn list_match_sessions(&self, limit: i64) -> DbResult<Vec<MatchSession>> {
        Ok(sqlx::query_as(
            "SELECT * FROM matchmaking_sessions ORDER BY played_at DESC, id DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 5000))
        .fetch_all(self.pool())
        .await?)
    }

    /// Delete a record.
    pub async fn delete_match_session(&self, id: i64) -> DbResult<()> {
        let n = sqlx::query("DELETE FROM matchmaking_sessions WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?
            .rows_affected();
        if n == 0 {
            Err(DbError::NotFound(format!("session {id}")))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(result: &str, country: Option<&str>) -> NewMatchSession {
        NewMatchSession {
            mode: "premier".into(),
            vpn_profile_id: None,
            public_ip_country: Some("ru".into()),
            server_country: country.map(Into::into),
            server_location: None,
            server_ip: Some(String::new()),
            relay_pop: Some("sto".into()),
            ping_ms: Some(65.0),
            packet_loss: Some(0.0),
            result: result.into(),
            notes: None,
            played_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn validation_and_crud() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let s = db
            .insert_match_session(&session("unknown", None))
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.server_ip, None, "blank becomes NULL");
        assert_eq!(s.public_ip_country.as_deref(), Some("RU"));
        assert!(
            db.insert_match_session(&session("russian_server", None))
                .await
                .is_err(),
            "unverified claim refused"
        );
        assert!(
            db.insert_match_session(&session("russian_server", Some("ru")))
                .await
                .is_ok()
        );
        let mut bad = session("unknown", None);
        bad.server_ip = Some("1.2.3.4' OR 1=1".into());
        assert!(db.insert_match_session(&bad).await.is_err());
        let mut bad = session("unknown", None);
        bad.packet_loss = Some(150.0);
        assert!(db.insert_match_session(&bad).await.is_err());
        assert_eq!(
            db.list_match_sessions(10)
                .await
                .map(|v| v.len())
                .unwrap_or(0),
            2
        );
        assert!(db.delete_match_session(s.id).await.is_ok());
    }
}

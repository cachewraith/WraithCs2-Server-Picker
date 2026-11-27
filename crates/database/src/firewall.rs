//! `firewall_changes` repository: audit log and rollback source.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

use crate::{Database, DbError, DbResult, now};

/// Stored change.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct FirewallChange {
    pub id: i64,
    pub action: String,
    pub plan_json: String,
    pub previous_plan_json: Option<String>,
    pub script: String,
    pub status: String,
    pub message: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Database {
    /// Record a change attempt.
    pub async fn insert_firewall_change(
        &self,
        action: &str,
        plan_json: &str,
        previous_plan_json: Option<&str>,
        script: &str,
        status: &str,
        message: Option<&str>,
    ) -> DbResult<i64> {
        if !["apply", "remove", "rollback"].contains(&action)
            || !["applied", "failed", "dry_run"].contains(&status)
        {
            return Err(DbError::Invalid(
                "invalid firewall change action/status".into(),
            ));
        }
        Ok(sqlx::query(
            "INSERT INTO firewall_changes (action, plan_json, previous_plan_json, script, status, message, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(action)
        .bind(plan_json)
        .bind(previous_plan_json)
        .bind(script)
        .bind(status)
        .bind(message)
        .bind(now())
        .execute(self.pool())
        .await?
        .last_insert_rowid())
    }

    /// Most recent successfully applied change (the rollback source).
    pub async fn latest_applied_firewall_change(&self) -> DbResult<Option<FirewallChange>> {
        Ok(sqlx::query_as("SELECT * FROM firewall_changes WHERE status = 'applied' ORDER BY created_at DESC, id DESC LIMIT 1")
            .fetch_optional(self.pool())
            .await?)
    }

    /// History.
    pub async fn list_firewall_changes(&self, limit: i64) -> DbResult<Vec<FirewallChange>> {
        Ok(sqlx::query_as(
            "SELECT * FROM firewall_changes ORDER BY created_at DESC, id DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(self.pool())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn audit_log() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            db.insert_firewall_change("apply", "{}", None, "script", "dry_run", None)
                .await
                .is_ok()
        );
        assert!(
            db.latest_applied_firewall_change()
                .await
                .ok()
                .flatten()
                .is_none(),
            "dry runs are not rollback sources"
        );
        assert!(
            db.insert_firewall_change(
                "apply",
                "{\"block\":[]}",
                Some("{}"),
                "script",
                "applied",
                None
            )
            .await
            .is_ok()
        );
        assert!(
            db.latest_applied_firewall_change()
                .await
                .ok()
                .flatten()
                .is_some()
        );
        assert!(
            db.insert_firewall_change("flush", "{}", None, "", "applied", None)
                .await
                .is_err()
        );
        assert_eq!(
            db.list_firewall_changes(10)
                .await
                .map(|v| v.len())
                .unwrap_or(0),
            2
        );
    }
}

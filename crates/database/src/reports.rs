//! `diagnostic_reports` repository.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

use crate::{Database, DbResult, now};

/// Stored report (JSON payload).
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct DiagnosticReportRow {
    pub id: i64,
    pub kind: String,
    pub profile_id: Option<i64>,
    pub verdict: Option<String>,
    pub report_json: String,
    pub created_at: DateTime<Utc>,
}

impl Database {
    /// Store a report.
    pub async fn insert_report(
        &self,
        kind: &str,
        profile_id: Option<i64>,
        verdict: Option<&str>,
        report_json: &str,
    ) -> DbResult<i64> {
        Ok(sqlx::query("INSERT INTO diagnostic_reports (kind, profile_id, verdict, report_json, created_at) VALUES (?, ?, ?, ?, ?)")
            .bind(kind)
            .bind(profile_id)
            .bind(verdict)
            .bind(report_json)
            .bind(now())
            .execute(self.pool())
            .await?
            .last_insert_rowid())
    }

    /// Latest report of a kind (any kind when `None`).
    pub async fn latest_report(&self, kind: Option<&str>) -> DbResult<Option<DiagnosticReportRow>> {
        Ok(match kind {
            Some(k) => sqlx::query_as("SELECT * FROM diagnostic_reports WHERE kind = ? ORDER BY created_at DESC, id DESC LIMIT 1")
                .bind(k)
                .fetch_optional(self.pool())
                .await?,
            None => sqlx::query_as("SELECT * FROM diagnostic_reports ORDER BY created_at DESC, id DESC LIMIT 1").fetch_optional(self.pool()).await?,
        })
    }

    /// Report history.
    pub async fn list_reports(&self, limit: i64) -> DbResult<Vec<DiagnosticReportRow>> {
        Ok(sqlx::query_as(
            "SELECT * FROM diagnostic_reports ORDER BY created_at DESC, id DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 1000))
        .fetch_all(self.pool())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn latest() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(db.latest_report(None).await.ok().flatten().is_none());
        assert!(
            db.insert_report("matchmaking", Some(2), Some("not_suitable"), "{}")
                .await
                .is_ok()
        );
        assert!(
            db.insert_report("quick", None, None, "{\"a\":1}")
                .await
                .is_ok()
        );
        assert_eq!(
            db.latest_report(Some("matchmaking"))
                .await
                .ok()
                .flatten()
                .map(|r| r.kind)
                .as_deref(),
            Some("matchmaking")
        );
        assert_eq!(
            db.latest_report(None)
                .await
                .ok()
                .flatten()
                .map(|r| r.kind)
                .as_deref(),
            Some("quick")
        );
    }
}

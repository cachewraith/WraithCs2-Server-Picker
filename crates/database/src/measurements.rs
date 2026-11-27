//! `network_measurements` repository.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use wraith_core::stats::LatencyStats;

use crate::{Database, DbError, DbResult, now};

/// Stored measurement.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Measurement {
    pub id: i64,
    pub target: String,
    pub target_type: String,
    pub pop_code: Option<String>,
    pub latency_ms: Option<f64>,
    pub min_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub packet_loss: f64,
    pub samples_sent: i64,
    pub samples_received: i64,
    pub method: String,
    pub interface_name: Option<String>,
    pub vpn_profile_id: Option<i64>,
    pub measured_at: DateTime<Utc>,
}

/// Input for a new measurement.
#[derive(Debug, Clone)]
pub struct NewMeasurement<'a> {
    pub target: &'a str,
    pub target_type: &'a str,
    pub pop_code: Option<&'a str>,
    pub stats: &'a LatencyStats,
    pub interface_name: Option<&'a str>,
    pub vpn_profile_id: Option<i64>,
}

const TARGET_TYPES: [&str; 6] = [
    "dns_resolver",
    "vpn_endpoint",
    "sdr_relay",
    "custom",
    "gateway",
    "monitor",
];

impl Database {
    /// Insert one measurement.
    pub async fn insert_measurement(&self, m: &NewMeasurement<'_>) -> DbResult<i64> {
        self.insert_measurements(std::slice::from_ref(m))
            .await
            .map(|ids| ids.first().copied().unwrap_or_default())
    }

    /// Insert several measurements in one transaction.
    pub async fn insert_measurements(&self, items: &[NewMeasurement<'_>]) -> DbResult<Vec<i64>> {
        let ts = now();
        let mut tx = self.pool().begin().await?;
        let mut ids = Vec::with_capacity(items.len());
        for m in items {
            if !TARGET_TYPES.contains(&m.target_type) {
                return Err(DbError::Invalid(format!(
                    "unknown target type {:?}",
                    m.target_type
                )));
            }
            let id = sqlx::query(
                "INSERT INTO network_measurements (target, target_type, pop_code, latency_ms, min_ms, max_ms, jitter_ms, packet_loss,
                    samples_sent, samples_received, method, interface_name, vpn_profile_id, measured_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'icmp', ?, ?, ?)",
            )
            .bind(m.target)
            .bind(m.target_type)
            .bind(m.pop_code)
            .bind(m.stats.avg_ms)
            .bind(m.stats.min_ms)
            .bind(m.stats.max_ms)
            .bind(m.stats.jitter_ms)
            .bind(m.stats.packet_loss_pct)
            .bind(i64::from(m.stats.sent))
            .bind(i64::from(m.stats.received))
            .bind(m.interface_name)
            .bind(m.vpn_profile_id)
            .bind(ts)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            ids.push(id);
        }
        tx.commit().await?;
        Ok(ids)
    }

    /// Most recent measurements, optionally for one target.
    pub async fn recent_measurements(
        &self,
        target: Option<&str>,
        limit: i64,
    ) -> DbResult<Vec<Measurement>> {
        let limit = limit.clamp(1, 5000);
        Ok(match target {
            Some(t) => sqlx::query_as("SELECT * FROM network_measurements WHERE target = ? ORDER BY measured_at DESC, id DESC LIMIT ?")
                .bind(t)
                .bind(limit)
                .fetch_all(self.pool())
                .await?,
            None => sqlx::query_as("SELECT * FROM network_measurements ORDER BY measured_at DESC, id DESC LIMIT ?")
                .bind(limit)
                .fetch_all(self.pool())
                .await?,
        })
    }

    /// Delete measurements older than `before`.
    pub async fn prune_measurements(&self, before: DateTime<Utc>) -> DbResult<u64> {
        Ok(
            sqlx::query("DELETE FROM network_measurements WHERE measured_at < ?")
                .bind(before)
                .execute(self.pool())
                .await?
                .rows_affected(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::stats::summarize;

    #[tokio::test]
    async fn insert_and_query() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let s = summarize(5, &[200.0, 201.0, 202.0]);
        let items = [
            NewMeasurement {
                target: "155.133.248.36",
                target_type: "sdr_relay",
                pop_code: Some("ams"),
                stats: &s,
                interface_name: Some("wlo1"),
                vpn_profile_id: None,
            },
            NewMeasurement {
                target: "1.1.1.1",
                target_type: "dns_resolver",
                pop_code: None,
                stats: &s,
                interface_name: None,
                vpn_profile_id: None,
            },
        ];
        assert_eq!(
            db.insert_measurements(&items)
                .await
                .map(|v| v.len())
                .unwrap_or(0),
            2
        );
        let ams = db
            .recent_measurements(Some("155.133.248.36"), 10)
            .await
            .unwrap_or_default();
        assert_eq!(ams.len(), 1);
        assert_eq!(ams[0].packet_loss, 40.0);
        assert_eq!(ams[0].jitter_ms, Some(1.0));
        let bad = [NewMeasurement {
            target: "x",
            target_type: "evil",
            pop_code: None,
            stats: &s,
            interface_name: None,
            vpn_profile_id: None,
        }];
        assert!(db.insert_measurements(&bad).await.is_err());
        assert_eq!(
            db.recent_measurements(None, 10)
                .await
                .map(|v| v.len())
                .unwrap_or(0),
            2,
            "failed batch rolled back"
        );
        assert_eq!(
            db.prune_measurements(Utc::now() + chrono::Duration::seconds(5))
                .await
                .unwrap_or(0),
            2
        );
    }
}

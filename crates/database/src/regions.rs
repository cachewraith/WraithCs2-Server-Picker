//! `regions`, `relay_endpoints` and `sdr_snapshots` repositories.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;

use crate::{Database, DbResult, now};

/// Neutral input describing one POP (mapped from the SDR crate by the caller).
#[derive(Debug, Clone)]
pub struct PopRecord {
    pub code: String,
    pub description: Option<String>,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub city: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub tier: Option<i64>,
    pub partners: Option<i64>,
    pub location_confidence: String,
    pub relays: Vec<RelayRecord>,
}

/// One relay of a [`PopRecord`].
#[derive(Debug, Clone)]
pub struct RelayRecord {
    pub ip_address: String,
    pub cidr: String,
    pub port_min: Option<i64>,
    pub port_max: Option<i64>,
}

/// Snapshot metadata.
#[derive(Debug, Clone)]
pub struct SnapshotRecord<'a> {
    pub revision: Option<i64>,
    pub sha256: &'a str,
    pub source_url: &'a str,
    pub fetched_at: DateTime<Utc>,
    pub changes_json: &'a str,
}

/// Stored POP.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct RegionRow {
    pub id: i64,
    pub pop_code: String,
    pub description: Option<String>,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub city: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub tier: Option<i64>,
    pub partners: Option<i64>,
    pub location_confidence: String,
    pub source: String,
    pub sdr_revision: Option<i64>,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub removed_at: Option<DateTime<Utc>>,
}

/// Stored relay.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct RelayRow {
    pub id: i64,
    pub region_id: i64,
    pub ip_address: String,
    pub cidr: String,
    pub port_min: Option<i64>,
    pub port_max: Option<i64>,
    pub endpoint_type: String,
    pub source: String,
    pub confidence: String,
    pub last_verified_at: DateTime<Utc>,
}

/// Stored snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct SnapshotRow {
    pub id: i64,
    pub revision: Option<i64>,
    pub sha256: String,
    pub source_url: String,
    pub fetched_at: DateTime<Utc>,
    pub pop_count: i64,
    pub relay_count: i64,
    pub changes_json: String,
}

/// What a sync changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SyncSummary {
    pub pops: usize,
    pub relays: usize,
    pub marked_removed: u64,
}

impl Database {
    /// Replace stored POP/relay data with a new SDR snapshot in one transaction.
    /// POPs missing from the snapshot are marked `removed_at`, not deleted, so
    /// history (e.g. old measurements) stays interpretable.
    pub async fn sync_sdr(
        &self,
        source: &str,
        snapshot: &SnapshotRecord<'_>,
        pops: &[PopRecord],
    ) -> DbResult<SyncSummary> {
        let ts = now();
        let mut tx = self.pool().begin().await?;
        let mut summary = SyncSummary {
            pops: pops.len(),
            ..Default::default()
        };
        for p in pops {
            let (id,): (i64,) = sqlx::query_as(
                "INSERT INTO regions (pop_code, description, country_code, country_name, city, latitude, longitude, tier, partners,
                                      location_confidence, source, sdr_revision, first_seen_at, last_seen_at, removed_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)
                 ON CONFLICT(pop_code) DO UPDATE SET
                    description = excluded.description, country_code = excluded.country_code, country_name = excluded.country_name,
                    city = excluded.city, latitude = excluded.latitude, longitude = excluded.longitude, tier = excluded.tier,
                    partners = excluded.partners, location_confidence = excluded.location_confidence, source = excluded.source,
                    sdr_revision = excluded.sdr_revision, last_seen_at = excluded.last_seen_at, removed_at = NULL
                 RETURNING id",
            )
            .bind(&p.code)
            .bind(&p.description)
            .bind(&p.country_code)
            .bind(&p.country_name)
            .bind(&p.city)
            .bind(p.latitude)
            .bind(p.longitude)
            .bind(p.tier)
            .bind(p.partners)
            .bind(&p.location_confidence)
            .bind(source)
            .bind(snapshot.revision)
            .bind(ts)
            .bind(ts)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM relay_endpoints WHERE region_id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            for r in &p.relays {
                sqlx::query(
                    "INSERT OR IGNORE INTO relay_endpoints (region_id, ip_address, cidr, port_min, port_max, endpoint_type, source, confidence, last_verified_at)
                     VALUES (?, ?, ?, ?, ?, 'sdr_relay', ?, 'sourced', ?)",
                )
                .bind(id)
                .bind(&r.ip_address)
                .bind(&r.cidr)
                .bind(r.port_min)
                .bind(r.port_max)
                .bind(source)
                .bind(ts)
                .execute(&mut *tx)
                .await?;
                summary.relays += 1;
            }
        }
        summary.marked_removed = sqlx::query(
            "UPDATE regions SET removed_at = ? WHERE removed_at IS NULL AND last_seen_at < ?",
        )
        .bind(ts)
        .bind(ts)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        sqlx::query(
            "INSERT INTO sdr_snapshots (revision, sha256, source_url, fetched_at, pop_count, relay_count, changes_json) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(snapshot.revision)
        .bind(snapshot.sha256)
        .bind(snapshot.source_url)
        .bind(snapshot.fetched_at)
        .bind(i64::try_from(summary.pops).unwrap_or(i64::MAX))
        .bind(i64::try_from(summary.relays).unwrap_or(i64::MAX))
        .bind(snapshot.changes_json)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(summary)
    }

    /// Current (not removed) POPs.
    pub async fn list_regions(&self) -> DbResult<Vec<RegionRow>> {
        Ok(sqlx::query_as(
            "SELECT * FROM regions WHERE removed_at IS NULL ORDER BY country_code, pop_code",
        )
        .fetch_all(self.pool())
        .await?)
    }

    /// All relays of current POPs.
    pub async fn list_relays(&self) -> DbResult<Vec<RelayRow>> {
        Ok(sqlx::query_as(
            "SELECT r.* FROM relay_endpoints r JOIN regions g ON g.id = r.region_id WHERE g.removed_at IS NULL ORDER BY r.region_id, r.ip_address",
        )
        .fetch_all(self.pool())
        .await?)
    }

    /// Most recent snapshot.
    pub async fn latest_sdr_snapshot(&self) -> DbResult<Option<SnapshotRow>> {
        Ok(
            sqlx::query_as("SELECT * FROM sdr_snapshots ORDER BY fetched_at DESC, id DESC LIMIT 1")
                .fetch_optional(self.pool())
                .await?,
        )
    }

    /// Snapshot history.
    pub async fn list_sdr_snapshots(&self, limit: i64) -> DbResult<Vec<SnapshotRow>> {
        Ok(
            sqlx::query_as("SELECT * FROM sdr_snapshots ORDER BY fetched_at DESC, id DESC LIMIT ?")
                .bind(limit.clamp(1, 500))
                .fetch_all(self.pool())
                .await?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pop(code: &str, relays: &[&str]) -> PopRecord {
        PopRecord {
            code: code.into(),
            description: Some(format!("{code} desc")),
            country_code: Some("SE".into()),
            country_name: Some("Sweden".into()),
            city: Some("Stockholm".into()),
            latitude: Some(59.3),
            longitude: Some(18.0),
            tier: Some(1),
            partners: Some(1),
            location_confidence: "parsed".into(),
            relays: relays
                .iter()
                .map(|ip| RelayRecord {
                    ip_address: (*ip).into(),
                    cidr: format!("{ip}/32"),
                    port_min: Some(27015),
                    port_max: Some(27060),
                })
                .collect(),
        }
    }

    fn snap(sha: &str) -> SnapshotRecord<'_> {
        SnapshotRecord {
            revision: Some(1),
            sha256: sha,
            source_url: "https://api.steampowered.com/...",
            fetched_at: Utc::now(),
            changes_json: "{}",
        }
    }

    #[tokio::test]
    async fn sync_upserts_and_marks_removed() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let s = db
            .sync_sdr(
                "valve",
                &snap("a"),
                &[
                    pop("sto", &["155.133.252.1", "155.133.252.2"]),
                    pop("hel", &[]),
                ],
            )
            .await
            .unwrap_or_default();
        assert_eq!((s.pops, s.relays), (2, 2));
        assert_eq!(db.list_regions().await.map(|r| r.len()).unwrap_or(0), 2);
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        let s = db
            .sync_sdr("valve", &snap("b"), &[pop("sto", &["155.133.252.3"])])
            .await
            .unwrap_or_default();
        assert_eq!(s.marked_removed, 1);
        let regions = db.list_regions().await.unwrap_or_default();
        assert_eq!(regions.len(), 1);
        let relays = db.list_relays().await.unwrap_or_default();
        assert_eq!(relays.len(), 1);
        assert_eq!(relays[0].ip_address, "155.133.252.3");
        assert_eq!(
            db.latest_sdr_snapshot()
                .await
                .ok()
                .flatten()
                .map(|s| s.sha256)
                .as_deref(),
            Some("b")
        );
        assert_eq!(
            db.list_sdr_snapshots(10)
                .await
                .map(|s| s.len())
                .unwrap_or(0),
            2
        );
    }
}

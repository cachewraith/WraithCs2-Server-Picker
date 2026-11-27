//! SQLite persistence (SQLx) with embedded migrations.
//!
//! All multi-step modifications run inside transactions. No secrets are
//! stored: WireGuard keys stay in the 0600 profile files.

pub mod firewall;
pub mod measurements;
pub mod profiles;
pub mod regions;
pub mod reports;
pub mod sessions;
pub mod vpn;

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};

/// Errors from the persistence layer.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid data: {0}")]
    Invalid(String),
}

/// Convenience alias.
pub type DbResult<T> = Result<T, DbError>;

/// Embedded migrations from `crates/database/migrations`.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Handle to the database.
#[derive(Clone, Debug)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Open (creating if needed) the database file and run migrations.
    pub async fn open(path: &Path) -> DbResult<Self> {
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;
        Self::from_pool(pool).await
    }

    /// In-memory database for tests.
    pub async fn in_memory() -> DbResult<Self> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
        // A single connection: every new in-memory connection is a new database.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> DbResult<Self> {
        MIGRATOR.run(&pool).await?;
        Ok(Self { pool })
    }

    /// Underlying pool.
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Close all connections.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

pub(crate) fn now() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

pub(crate) fn check_len(field: &str, value: Option<&str>, max: usize) -> DbResult<()> {
    match value {
        Some(v) if v.chars().count() > max => Err(DbError::Invalid(format!(
            "{field} is longer than {max} characters"
        ))),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrations_apply_and_seed_profiles() {
        let db = Database::in_memory()
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM region_profiles")
            .fetch_one(db.pool())
            .await
            .unwrap_or((0,));
        assert_eq!(n.0, 4);
        let fk: (i64,) = sqlx::query_as("PRAGMA foreign_keys")
            .fetch_one(db.pool())
            .await
            .unwrap_or((0,));
        assert_eq!(fk.0, 1);
        // Re-running migrations is a no-op.
        assert!(MIGRATOR.run(db.pool()).await.is_ok());
    }

    #[tokio::test]
    async fn file_database_persists() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let path = dir.path().join("t.sqlite3");
        let db = Database::open(&path)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        db.close().await;
        let db = Database::open(&path)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let n: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM region_profiles")
            .fetch_one(db.pool())
            .await
            .unwrap_or((0,));
        assert_eq!(n.0, 4);
    }
}

//! Which operations have already been shown as a notification on this
//! device, whoever showed them: the app as its node takes an operation in, or
//! the handler of a push, which on iOS runs in a process of its own over the
//! same files. Each shows an operation only if it is the first to record it,
//! so the same operation never shows twice.

use std::{path::Path, time::Duration};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tool::OpHash;

use crate::ToolNodeError;

/// One for the whole device, every tool's operations together. Cheap to
/// clone.
#[derive(Clone, Debug)]
pub struct NotifiedOperations {
    pool: sqlx::SqlitePool,
}

impl NotifiedOperations {
    /// Opens the record at `path`, made if there is none. Two processes may
    /// write to it at once: WAL, and waiting for the other's write.
    pub async fn open(path: &Path) -> Result<Self, ToolNodeError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(options)
            .await
            .map_err(ToolNodeError::database)?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS notified_operations (
                hash BLOB PRIMARY KEY,
                notified_at INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .map_err(ToolNodeError::database)?;
        // A push for an operation comes within days of it, if at all.
        sqlx::query("DELETE FROM notified_operations WHERE notified_at < ?")
            .bind(now_millis() - KEPT.as_millis() as i64)
            .execute(&pool)
            .await
            .map_err(ToolNodeError::database)?;
        Ok(NotifiedOperations { pool })
    }

    /// Records that `hash` is being shown. True if nothing had shown it yet,
    /// so the caller shows it; false if another path did.
    pub async fn first_to_show(&self, hash: &OpHash) -> Result<bool, ToolNodeError> {
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO notified_operations (hash, notified_at) VALUES (?, ?)",
        )
        .bind(hash.as_bytes().as_slice())
        .bind(now_millis())
        .execute(&self.pool)
        .await
        .map_err(ToolNodeError::database)?;
        Ok(inserted.rows_affected() == 1)
    }
}

/// How long an operation is remembered as shown.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_operation_is_shown_by_whoever_records_it_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notified.db");
        let app = NotifiedOperations::open(&path).await.unwrap();
        // As the push handler would, over the same file.
        let push = NotifiedOperations::open(&path).await.unwrap();
        let (one, other) = (OpHash::from([1; 32]), OpHash::from([2; 32]));

        assert!(push.first_to_show(&one).await.unwrap());
        assert!(!app.first_to_show(&one).await.unwrap());
        assert!(app.first_to_show(&other).await.unwrap());
        assert!(!app.first_to_show(&other).await.unwrap());
    }
}

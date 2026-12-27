//! The app and the handler of a push, which on iOS runs in a process of its own, write to the same
//! file: each shows an operation only if it is the first to record it.

use std::{path::Path, time::Duration};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tool::OpHash;

#[derive(Clone, Debug)]
pub struct NotifiedOperations {
    pool: sqlx::SqlitePool,
}

impl NotifiedOperations {
    /// Two processes may write to it at once: WAL, and waiting for the other's write.
    pub async fn open(path: &Path) -> Result<Self, sqlx::Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(options)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS notified_operations (
                hash BLOB PRIMARY KEY,
                notified_at INTEGER NOT NULL
            )",
        )
        .execute(&pool)
        .await?;
        // A push for an operation comes within days of it, if at all.
        sqlx::query("DELETE FROM notified_operations WHERE notified_at < ?")
            .bind(now_millis() - REMEMBERED_AS_SHOWN_FOR.as_millis() as i64)
            .execute(&pool)
            .await?;
        Ok(NotifiedOperations { pool })
    }

    /// False if it was claimed before. `what` happened to the operation, when more than one
    /// thing may: each is claimed on its own.
    pub async fn claim(&self, hash: &OpHash, what: &[u8]) -> Result<bool, sqlx::Error> {
        let key = [hash.as_bytes().as_slice(), what].concat();
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO notified_operations (hash, notified_at) VALUES (?, ?)",
        )
        .bind(key)
        .bind(now_millis())
        .execute(&self.pool)
        .await?;
        Ok(inserted.rows_affected() == 1)
    }
}

const REMEMBERED_AS_SHOWN_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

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
        let push = NotifiedOperations::open(&path).await.unwrap();
        let (one, other) = (OpHash::from([1; 32]), OpHash::from([2; 32]));

        assert!(push.claim(&one, b"").await.unwrap());
        assert!(!app.claim(&one, b"").await.unwrap());
        assert!(app.claim(&other, b"").await.unwrap());
        assert!(!app.claim(&other, b"").await.unwrap());
    }

    #[tokio::test]
    async fn what_else_happens_to_an_operation_is_claimed_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let notified = NotifiedOperations::open(&dir.path().join("notified.db"))
            .await
            .unwrap();
        let request = OpHash::from([1; 32]);

        assert!(notified.claim(&request, b"arrived").await.unwrap());
        assert!(notified.claim(&request, b"accepted").await.unwrap());
        assert!(!notified.claim(&request, b"accepted").await.unwrap());
        // Kept as the app starts again.
        let reopened = NotifiedOperations::open(&dir.path().join("notified.db"))
            .await
            .unwrap();
        assert!(!reopened.claim(&request, b"arrived").await.unwrap());
    }
}

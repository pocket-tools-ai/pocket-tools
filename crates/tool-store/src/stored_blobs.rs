//! What only this device knows of the blobs it stored: an operation names just
//! their hashes, so none of this travels.

use rusqlite::{OptionalExtension, params};
use tool::{BlobHash, TopicId};

use crate::{
    StoreError,
    database::{SharedDatabase, hex_column_if_written},
};

pub const MAX_BLOB_BYTES: u64 = 50 * 1024 * 1024;

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS stored_blobs (
    blob TEXT PRIMARY KEY,
    mime TEXT NOT NULL,
    -- The private topic it was encrypted for, if it was.
    private_topic TEXT
);
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredBlob {
    pub mime: String,
    /// The private topic it is encrypted for.
    pub private_topic: Option<TopicId>,
}

#[derive(Clone)]
pub struct StoredBlobs {
    database: SharedDatabase,
}

impl StoredBlobs {
    pub(crate) fn new(database: SharedDatabase) -> Self {
        StoredBlobs { database }
    }

    pub fn save_stored_blob(&self, blob: &BlobHash, stored: &StoredBlob) -> Result<(), StoreError> {
        self.database.lock().connection.execute(
            "INSERT OR REPLACE INTO stored_blobs (blob, mime, private_topic) VALUES (?1, ?2, ?3)",
            params![
                blob.to_string(),
                stored.mime,
                stored.private_topic.map(|topic| topic.to_string())
            ],
        )?;
        Ok(())
    }

    /// None for a blob that arrived from someone else.
    pub fn get(&self, blob: &BlobHash) -> Result<Option<StoredBlob>, StoreError> {
        let found = self
            .database
            .lock()
            .connection
            .query_row(
                "SELECT mime, private_topic FROM stored_blobs WHERE blob = ?1",
                [blob.to_string()],
                |row| {
                    Ok(StoredBlob {
                        mime: row.get(0)?,
                        private_topic: hex_column_if_written(row, 1)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }
}

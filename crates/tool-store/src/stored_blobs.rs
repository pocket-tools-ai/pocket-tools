//! What this device knows of the blobs the tool stored on it, which their
//! bytes do not say: an operation names hashes and nothing else, so none of
//! this travels.

use rusqlite::{OptionalExtension, params};
use tool::{BlobHash, TopicId};

use crate::{
    StoreError,
    database::{SharedDatabase, hex_column},
};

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
    /// What kind of bytes it holds, as the tool said.
    pub mime: String,
    /// The private topic it was encrypted for: only an operation there can
    /// name it, and reading it decrypts it with that topic's secrets.
    pub private_topic: Option<TopicId>,
}

/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct StoredBlobs {
    database: SharedDatabase,
}

impl StoredBlobs {
    pub(crate) fn new(database: SharedDatabase) -> Self {
        StoredBlobs { database }
    }

    pub fn remember(&self, blob: &BlobHash, stored: &StoredBlob) -> Result<(), StoreError> {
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

    /// Nothing for a blob that arrived from someone else.
    pub fn get(&self, blob: &BlobHash) -> Result<Option<StoredBlob>, StoreError> {
        let found = self
            .database
            .lock()
            .connection
            .query_row(
                "SELECT mime, private_topic FROM stored_blobs WHERE blob = ?1",
                [blob.to_string()],
                |row| {
                    let private_topic = match row.get_ref(1)? {
                        rusqlite::types::ValueRef::Null => None,
                        _ => Some(hex_column(row, 1)?),
                    };
                    Ok(StoredBlob {
                        mime: row.get(0)?,
                        private_topic,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }
}

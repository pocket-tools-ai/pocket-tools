use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Op, Status, Topic};

#[derive(thiserror::Error, Debug)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a stored value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS identity (author TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS topics (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    network TEXT NOT NULL,
    topic TEXT NOT NULL UNIQUE,
    topic_type TEXT NOT NULL,
    key TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS operations (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    network TEXT NOT NULL,
    topic TEXT NOT NULL,
    author TEXT NOT NULL,
    seq INTEGER NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    deps TEXT NOT NULL,
    op_type TEXT NOT NULL,
    payload TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    -- received | schema-ok | valid | rejected
    status TEXT NOT NULL,
    UNIQUE (topic, author, seq)
);
";

/// Decrypted operations sit here in plain text, so the file itself is
/// encrypted with SQLCipher.
pub struct Store {
    connection: Connection,
}

impl Store {
    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        let key_hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
        connection.pragma_update(None, "key", format!("x'{key_hex}'"))?;
        Self::prepared(connection)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::prepared(Connection::open_in_memory()?)
    }

    fn prepared(connection: Connection) -> Result<Self, StoreError> {
        connection.execute_batch(SCHEMA)?;
        Ok(Store { connection })
    }

    /// Stands in for this device's signing key until p2panda provides one.
    pub fn author(&self) -> Result<String, StoreError> {
        let stored: Option<String> = self
            .connection
            .query_row("SELECT author FROM identity", [], |row| row.get(0))
            .optional()?;
        if let Some(author) = stored {
            return Ok(author);
        }
        let author: String =
            self.connection
                .query_row("SELECT lower(hex(randomblob(32)))", [], |row| row.get(0))?;
        self.connection
            .execute("INSERT INTO identity (author) VALUES (?1)", [&author])?;
        Ok(author)
    }

    pub fn insert_topic(&self, network: &str, topic: &Topic) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO topics (network, topic, topic_type, key) VALUES (?1, ?2, ?3, ?4)",
            params![network, topic.topic_ref, topic.topic_type, topic.key],
        )?;
        Ok(())
    }

    pub fn topics(&self, network: &str) -> Result<Vec<Topic>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT topic, topic_type, key FROM topics WHERE network = ?1 ORDER BY position",
        )?;
        let topics = query
            .query_map([network], |row| {
                Ok(Topic {
                    topic_ref: row.get(0)?,
                    topic_type: row.get(1)?,
                    key: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(topics)
    }

    pub fn topic_type(&self, network: &str, topic: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT topic_type FROM topics WHERE network = ?1 AND topic = ?2",
                [network, topic],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn authors(&self, network: &str, topic: &str) -> Result<Vec<String>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT author FROM operations
             WHERE network = ?1 AND topic = ?2 AND status = ?3
             GROUP BY author ORDER BY MIN(position)",
        )?;
        let authors = query
            .query_map([network, topic, Status::Valid.as_column()], |row| {
                row.get(0)
            })?
            .collect::<Result<_, _>>()?;
        Ok(authors)
    }

    pub fn insert_received(
        &self,
        network: &str,
        topic: &str,
        seq: u64,
        op: &Op,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO operations
             (network, topic, author, seq, hash, deps, op_type, payload, timestamp, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                network,
                topic,
                op.author,
                seq,
                op.hash,
                serde_json::to_string(&op.deps)?,
                op.op_type,
                op.payload.to_string(),
                op.timestamp,
                Status::Received.as_column(),
            ],
        )?;
        Ok(())
    }

    pub fn set_status(&self, hash: &str, status: Status) -> Result<(), StoreError> {
        self.connection.execute(
            "UPDATE operations SET status = ?1 WHERE hash = ?2",
            [status.as_column(), hash],
        )?;
        Ok(())
    }

    /// Operations no processor has looked at yet, in the order they arrived.
    pub fn received(&self, network: &str) -> Result<Vec<String>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT hash FROM operations WHERE network = ?1 AND status = ?2 ORDER BY position",
        )?;
        let hashes = query
            .query_map([network, Status::Received.as_column()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(hashes)
    }

    pub fn status_in_log(
        &self,
        topic: &str,
        author: &str,
        seq: u64,
    ) -> Result<Option<Status>, StoreError> {
        let column: Option<String> = self
            .connection
            .query_row(
                "SELECT status FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
                params![topic, author, seq],
                |row| row.get(0),
            )
            .optional()?;
        Ok(column.as_deref().map(Status::from_column))
    }

    pub fn delete_op(&self, hash: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM operations WHERE hash = ?1", [hash])?;
        Ok(())
    }

    /// One more than the highest sequence number the author has used.
    pub fn log_len(&self, topic: &str, author: &str) -> Result<u64, StoreError> {
        Ok(self.connection.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM operations WHERE topic = ?1 AND author = ?2",
            [topic, author],
            |row| row.get(0),
        )?)
    }

    /// The author's valid operations from `from_seq` on, oldest first.
    pub fn log_from(
        &self,
        network: &str,
        topic: &str,
        author: &str,
        from_seq: u64,
    ) -> Result<Vec<(u64, Op)>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT seq, hash, author, timestamp, op_type, payload, deps FROM operations
             WHERE network = ?1 AND topic = ?2 AND author = ?3 AND seq >= ?4 AND status = ?5
             ORDER BY seq",
        )?;
        let rows = query.query_map(
            params![network, topic, author, from_seq, Status::Valid.as_column()],
            |row| Ok((row.get::<_, u64>(0)?, op_columns(row, 1)?)),
        )?;
        rows.map(|row| {
            let (seq, columns) = row?;
            Ok((seq, columns.into_op()?))
        })
        .collect()
    }

    /// Valid operations of the topic that no other valid operation depends on.
    pub fn heads(&self, network: &str, topic: &str) -> Result<Vec<String>, StoreError> {
        let mut query = self.connection.prepare(
            "SELECT hash FROM operations AS head
             WHERE network = ?1 AND topic = ?2 AND status = ?3
               AND NOT EXISTS (
                 SELECT 1 FROM operations AS later, json_each(later.deps)
                 WHERE later.topic = head.topic AND later.status = ?3
                   AND json_each.value = head.hash)
             ORDER BY position",
        )?;
        let heads = query
            .query_map([network, topic, Status::Valid.as_column()], |row| {
                row.get(0)
            })?
            .collect::<Result<_, _>>()?;
        Ok(heads)
    }

    /// The operation with this hash, whatever its status.
    pub fn op(&self, network: &str, hash: &str) -> Result<Option<StoredOp>, StoreError> {
        let found = self
            .connection
            .query_row(
                "SELECT topic, seq, status, hash, author, timestamp, op_type, payload, deps
                 FROM operations WHERE network = ?1 AND hash = ?2",
                [network, hash],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u64>(1)?,
                        row.get::<_, String>(2)?,
                        op_columns(row, 3)?,
                    ))
                },
            )
            .optional()?;
        found
            .map(|(topic, seq, status, columns)| {
                Ok(StoredOp {
                    topic,
                    seq,
                    status: Status::from_column(&status),
                    op: columns.into_op()?,
                })
            })
            .transpose()
    }

    pub fn valid_op(&self, network: &str, hash: &str) -> Result<Option<StoredOp>, StoreError> {
        Ok(self
            .op(network, hash)?
            .filter(|stored| stored.status == Status::Valid))
    }

    pub fn delete_network(&self, network: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM operations WHERE network = ?1", [network])?;
        self.connection
            .execute("DELETE FROM topics WHERE network = ?1", [network])?;
        Ok(())
    }
}

pub struct StoredOp {
    pub topic: String,
    pub seq: u64,
    pub status: Status,
    pub op: Op,
}

struct OpColumns {
    hash: String,
    author: String,
    timestamp: u64,
    op_type: String,
    payload: String,
    deps: String,
}

fn op_columns(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<OpColumns> {
    Ok(OpColumns {
        hash: row.get(first)?,
        author: row.get(first + 1)?,
        timestamp: row.get(first + 2)?,
        op_type: row.get(first + 3)?,
        payload: row.get(first + 4)?,
        deps: row.get(first + 5)?,
    })
}

impl OpColumns {
    fn into_op(self) -> Result<Op, StoreError> {
        Ok(Op {
            hash: self.hash,
            author: self.author,
            timestamp: self.timestamp,
            op_type: self.op_type,
            payload: serde_json::from_str(&self.payload)?,
            deps: serde_json::from_str(&self.deps)?,
        })
    }
}

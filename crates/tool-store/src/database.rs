use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

use rusqlite::{Connection, OptionalExtension, params};

use tool::{BlobHash, TopicId};

use tool::Op;

use super::{Status, Topic, versions};

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a stored value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

/// The topic id in column `index`, which only this database wrote.
fn topic_column(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<TopicId> {
    row.get::<_, String>(index)?.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS topics (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    topic TEXT NOT NULL UNIQUE,
    topic_type TEXT NOT NULL,
    key TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS operations (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    topic TEXT NOT NULL,
    author TEXT NOT NULL,
    seq INTEGER NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    deps TEXT NOT NULL,
    op_type TEXT NOT NULL,
    payload TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    -- received | valid | rejected
    status TEXT NOT NULL,
    -- The hash of the rules files it was written under, as its author says.
    rules TEXT NOT NULL,
    -- The blobs it names, as a JSON list of hashes.
    blobs TEXT NOT NULL,
    UNIQUE (topic, author, seq)
);
CREATE INDEX IF NOT EXISTS operations_by_time ON operations (topic, author, timestamp);
CREATE TABLE IF NOT EXISTS blob_types (
    blob TEXT PRIMARY KEY,
    mime TEXT NOT NULL
);
";

pub struct Database {
    pub(crate) connection: Connection,
}

/// The one database a tool's stores share. Cheap to clone: every clone is
/// the same database.
#[derive(Clone)]
pub(crate) struct SharedDatabase(Arc<Mutex<Database>>);

impl SharedDatabase {
    pub(crate) fn new(database: Database) -> Self {
        SharedDatabase(Arc::new(Mutex::new(database)))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Database> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        Self::prepared(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        Self::prepared(Connection::open_in_memory()?)
    }

    fn prepared(connection: Connection) -> Result<Self, DatabaseError> {
        connection.execute_batch(SCHEMA)?;
        connection.execute_batch(versions::store::SCHEMA)?;
        Ok(Database { connection })
    }

    pub fn insert_topic(&self, topic: &Topic) -> Result<(), DatabaseError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO topics (topic, topic_type, key) VALUES (?1, ?2, ?3)",
            params![topic.id.to_string(), topic.topic_type, topic.key],
        )?;
        Ok(())
    }

    pub fn topics(&self) -> Result<Vec<Topic>, DatabaseError> {
        let mut query = self
            .connection
            .prepare("SELECT topic, topic_type, key FROM topics ORDER BY position")?;
        let rows = query.query_map([], |row| {
            Ok(Topic {
                id: topic_column(row, 0)?,
                topic_type: row.get(1)?,
                key: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT topic_type FROM topics WHERE topic = ?1",
                [topic.to_string()],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn authors(&self, topic: &TopicId) -> Result<Vec<String>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT author FROM operations
             WHERE topic = ?1 AND status = ?2
             GROUP BY author ORDER BY MIN(position)",
        )?;
        let authors = query
            .query_map(
                params![topic.to_string(), Status::Valid.as_column()],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(authors)
    }

    pub fn insert_received(&self, topic: &TopicId, seq: u64, op: &Op) -> Result<(), DatabaseError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO operations
             (topic, author, seq, hash, deps, op_type, payload, timestamp, status, rules, blobs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                topic.to_string(),
                op.author,
                seq,
                op.hash,
                serde_json::to_string(&op.deps)?,
                op.op_type,
                op.payload.to_string(),
                op.timestamp,
                Status::Received.as_column(),
                op.rules,
                serde_json::to_string(&op.blobs)?,
            ],
        )?;
        Ok(())
    }

    /// The rules the operation at `seq` in an author's log names, if it is
    /// there.
    pub fn rules_in_log(
        &self,
        topic: &TopicId,
        author: &str,
        seq: u64,
    ) -> Result<Option<String>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT rules FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
                params![topic.to_string(), author, seq],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_status(&self, hash: &str, status: Status) -> Result<(), DatabaseError> {
        self.connection.execute(
            "UPDATE operations SET status = ?1 WHERE hash = ?2",
            [status.as_column(), hash],
        )?;
        Ok(())
    }

    /// Operations the processors have not finished with, in the order they
    /// arrived.
    pub fn unfinished(&self) -> Result<Vec<String>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT hash FROM operations WHERE status NOT IN (?1, ?2) ORDER BY position",
        )?;
        let hashes = query
            .query_map(
                [Status::Valid.as_column(), Status::Rejected.as_column()],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(hashes)
    }

    pub fn status_in_log(
        &self,
        topic: &TopicId,
        author: &str,
        seq: u64,
    ) -> Result<Option<Status>, DatabaseError> {
        let column: Option<String> = self
            .connection
            .query_row(
                "SELECT status FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
                params![topic.to_string(), author, seq],
                |row| row.get(0),
            )
            .optional()?;
        Ok(column.as_deref().map(Status::from_column))
    }

    pub fn delete_op(&self, hash: &str) -> Result<(), DatabaseError> {
        self.connection
            .execute("DELETE FROM operations WHERE hash = ?1", [hash])?;
        Ok(())
    }

    /// One more than the highest sequence number the author has used.
    pub fn log_len(&self, topic: &TopicId, author: &str) -> Result<u64, DatabaseError> {
        Ok(self.connection.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM operations WHERE topic = ?1 AND author = ?2",
            params![topic.to_string(), author],
            |row| row.get(0),
        )?)
    }

    /// The author's valid operations from `from_seq` on, oldest first.
    pub fn log_from(
        &self,
        topic: &TopicId,
        author: &str,
        from_seq: u64,
    ) -> Result<Vec<(u64, Op)>, DatabaseError> {
        self.log_where(topic, author, "seq >= ?4", params![from_seq])
    }

    /// The author's valid operations with a sequence number from `start` up
    /// to, not including, `end`, oldest first.
    pub fn log_range(
        &self,
        topic: &TopicId,
        author: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<(u64, Op)>, DatabaseError> {
        self.log_where(
            topic,
            author,
            "seq >= ?4 AND seq < ?5",
            // SQLite's integers are signed.
            params![start, end.min(i64::MAX as u64)],
        )
    }

    /// The author's valid operations whose timestamp is `start` or later and
    /// before `end`, in the log's order. Without a bound, that side is open.
    pub fn log_between_timestamps(
        &self,
        topic: &TopicId,
        author: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<(u64, Op)>, DatabaseError> {
        self.log_where(
            topic,
            author,
            "(?4 IS NULL OR timestamp >= ?4) AND (?5 IS NULL OR timestamp < ?5)",
            params![start, end.map(|end| end.min(i64::MAX as u64))],
        )
    }

    /// The author's valid operations that `also` holds for, oldest first.
    /// `also` names its own parameters from `?4` on.
    fn log_where(
        &self,
        topic: &TopicId,
        author: &str,
        also: &str,
        also_params: &[&dyn rusqlite::ToSql],
    ) -> Result<Vec<(u64, Op)>, DatabaseError> {
        let mut query = self.connection.prepare(&format!(
            "SELECT seq, hash, author, timestamp, op_type, payload, deps, rules, blobs
             FROM operations
             WHERE topic = ?1 AND author = ?2 AND status = ?3 AND {also}
             ORDER BY seq"
        ))?;
        let topic = topic.to_string();
        let valid = Status::Valid.as_column();
        let mut all_params: Vec<&dyn rusqlite::ToSql> = vec![&topic, &author, &valid];
        all_params.extend_from_slice(also_params);
        let rows = query.query_map(all_params.as_slice(), |row| {
            Ok((row.get::<_, u64>(0)?, op_columns(row, 1)?))
        })?;
        rows.map(|row| {
            let (seq, columns) = row?;
            Ok((seq, columns.into_op()?))
        })
        .collect()
    }

    /// How many valid operations each author has in each topic. A valid log
    /// has no gaps, so that is one past its highest sequence number.
    pub fn log_lengths(&self) -> Result<Vec<(TopicId, String, u64)>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT topic, author, MAX(seq) + 1 FROM operations
             WHERE status = ?1
             GROUP BY topic, author ORDER BY MIN(position)",
        )?;
        let rows = query.query_map([Status::Valid.as_column()], |row| {
            Ok((topic_column(row, 0)?, row.get(1)?, row.get(2)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Valid operations of the topic that no other valid operation depends
    /// on.
    pub fn heads(&self, topic: &TopicId) -> Result<Vec<String>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT hash FROM operations AS head
             WHERE topic = ?1 AND status = ?2
               AND NOT EXISTS (
                 SELECT 1 FROM operations AS later, json_each(later.deps)
                 WHERE later.topic = head.topic AND later.status = ?2
                   AND json_each.value = head.hash)
             ORDER BY position",
        )?;
        let heads = query
            .query_map(
                params![topic.to_string(), Status::Valid.as_column()],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(heads)
    }

    /// The operation with this hash, whatever its status.
    pub fn op(&self, hash: &str) -> Result<Option<StoredOp>, DatabaseError> {
        let found = self
            .connection
            .query_row(
                "SELECT topic, seq, status, hash, author, timestamp, op_type, payload, deps,
                        rules, blobs
                 FROM operations WHERE hash = ?1",
                [hash],
                |row| {
                    Ok((
                        topic_column(row, 0)?,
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

    pub fn valid_op(&self, hash: &str) -> Result<Option<StoredOp>, DatabaseError> {
        Ok(self
            .op(hash)?
            .filter(|stored| stored.status == Status::Valid))
    }

    /// The operation at `seq` in the author's log, whatever its status.
    pub fn op_in_log(
        &self,
        topic: &TopicId,
        author: &str,
        seq: u64,
    ) -> Result<Option<Op>, DatabaseError> {
        let hash: Option<String> = self
            .connection
            .query_row(
                "SELECT hash FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
                params![topic.to_string(), author, seq],
                |row| row.get(0),
            )
            .optional()?;
        match hash {
            Some(hash) => Ok(self.op(&hash)?.map(|stored| stored.op)),
            None => Ok(None),
        }
    }

    /// Whether an operation the rules have not refused names the blob.
    pub fn names_blob(&self, blob: &BlobHash) -> Result<bool, DatabaseError> {
        Ok(self.connection.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM operations, json_each(operations.blobs)
                WHERE status != ?1 AND json_each.value = ?2)",
            params![Status::Rejected.as_column(), blob.to_string()],
            |row| row.get(0),
        )?)
    }

    /// The topic of an operation the rules have not refused that names the
    /// blob.
    pub fn topic_naming_blob(&self, blob: &BlobHash) -> Result<Option<TopicId>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT topic FROM operations, json_each(operations.blobs)
                 WHERE status != ?1 AND json_each.value = ?2 LIMIT 1",
                params![Status::Rejected.as_column(), blob.to_string()],
                |row| topic_column(row, 0),
            )
            .optional()?)
    }

    /// Every valid operation that names blobs, in the order they arrived.
    pub fn naming_blobs(&self) -> Result<Vec<StoredOp>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT hash FROM operations
             WHERE status = ?1 AND blobs != '[]' ORDER BY position",
        )?;
        let hashes: Vec<String> = query
            .query_map([Status::Valid.as_column()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut ops = Vec::new();
        for hash in hashes {
            ops.extend(self.op(&hash)?);
        }
        Ok(ops)
    }

    /// Remembers what kind of bytes a blob this device stored holds.
    pub fn set_blob_type(&self, blob: &BlobHash, mime: &str) -> Result<(), DatabaseError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO blob_types (blob, mime) VALUES (?1, ?2)",
            params![blob.to_string(), mime],
        )?;
        Ok(())
    }

    pub fn blob_type(&self, blob: &BlobHash) -> Result<Option<String>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT mime FROM blob_types WHERE blob = ?1",
                [blob.to_string()],
                |row| row.get(0),
            )
            .optional()?)
    }
}

pub struct StoredOp {
    pub topic: TopicId,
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
    rules: String,
    blobs: String,
}

fn op_columns(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<OpColumns> {
    Ok(OpColumns {
        hash: row.get(first)?,
        author: row.get(first + 1)?,
        timestamp: row.get(first + 2)?,
        op_type: row.get(first + 3)?,
        payload: row.get(first + 4)?,
        deps: row.get(first + 5)?,
        rules: row.get(first + 6)?,
        blobs: row.get(first + 7)?,
    })
}

impl OpColumns {
    fn into_op(self) -> Result<Op, DatabaseError> {
        Ok(Op {
            hash: self.hash,
            author: self.author,
            timestamp: self.timestamp,
            op_type: self.op_type,
            payload: serde_json::from_str(&self.payload)?,
            deps: serde_json::from_str(&self.deps)?,
            blobs: serde_json::from_str(&self.blobs)?,
            rules: self.rules,
        })
    }
}

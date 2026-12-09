use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};

use tool::{NotATopicId, Origin, TopicId};

use crate::{Op, Status, Topic};

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("a stored value is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    NotATopicId(#[from] NotATopicId),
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
    -- received | schema-ok | valid | rejected
    status TEXT NOT NULL,
    origin TEXT,
    UNIQUE (topic, author, seq)
);
";

pub struct Database {
    connection: Connection,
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
        drop_network_columns(&connection)?;
        add_origin_column(&connection)?;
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
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        rows.map(|row| {
            let (topic_id, topic_type, key) = row?;
            Ok(Topic {
                id: topic_id.parse()?,
                topic_type,
                key,
            })
        })
        .collect()
    }

    /// The topic this device is subscribed to with that id.
    pub fn topic(&self, topic: &TopicId) -> Result<Option<Topic>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT topic_type, key FROM topics WHERE topic = ?1",
                [topic.to_string()],
                |row| {
                    Ok(Topic {
                        id: *topic,
                        topic_type: row.get(0)?,
                        key: row.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Every valid operation of the topic, in the order they arrived.
    pub fn valid_ops(&self, topic: &TopicId) -> Result<Vec<Op>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT hash, author, timestamp, op_type, payload, deps, origin FROM operations
             WHERE topic = ?1 AND status = ?2 ORDER BY position",
        )?;
        let rows = query.query_map(
            params![topic.to_string(), Status::Valid.as_column()],
            |row| op_columns(row, 0),
        )?;
        rows.map(|row| row?.into_op()).collect()
    }

    /// The valid operations of the topic carried over from `origin`, other
    /// than `except`, as `(type, payload)`.
    pub fn carried_over_from(
        &self,
        topic: &TopicId,
        origin: &Origin,
        except: &str,
    ) -> Result<Vec<(String, serde_json::Value)>, DatabaseError> {
        let mut query = self.connection.prepare(
            "SELECT op_type, payload FROM operations
             WHERE topic = ?1 AND origin = ?2 AND status = ?3 AND hash != ?4",
        )?;
        let rows = query.query_map(
            params![
                topic.to_string(),
                serde_json::to_string(origin)?,
                Status::Valid.as_column(),
                except
            ],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )?;
        rows.map(|row| {
            let (op_type, payload) = row?;
            Ok((op_type, serde_json::from_str(&payload)?))
        })
        .collect()
    }

    /// The newest valid operation `author` signed in the topic.
    pub fn latest_by(
        &self,
        topic: &TopicId,
        author: &str,
    ) -> Result<Option<String>, DatabaseError> {
        Ok(self
            .connection
            .query_row(
                "SELECT hash FROM operations WHERE topic = ?1 AND author = ?2 AND status = ?3
                 ORDER BY seq DESC LIMIT 1",
                params![topic.to_string(), author, Status::Valid.as_column()],
                |row| row.get(0),
            )
            .optional()?)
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
             (topic, author, seq, hash, deps, op_type, payload, timestamp, status, origin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
                op.origin.as_ref().map(serde_json::to_string).transpose()?,
            ],
        )?;
        Ok(())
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
        let mut query = self
            .connection
            .prepare("SELECT hash FROM operations WHERE status IN (?1, ?2) ORDER BY position")?;
        let hashes = query
            .query_map(
                [Status::Received.as_column(), Status::SchemaOk.as_column()],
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
        let mut query = self.connection.prepare(
            "SELECT seq, hash, author, timestamp, op_type, payload, deps, origin FROM operations
             WHERE topic = ?1 AND author = ?2 AND seq >= ?3 AND status = ?4
             ORDER BY seq",
        )?;
        let rows = query.query_map(
            params![
                topic.to_string(),
                author,
                from_seq,
                Status::Valid.as_column()
            ],
            |row| Ok((row.get::<_, u64>(0)?, op_columns(row, 1)?)),
        )?;
        rows.map(|row| {
            let (seq, columns) = row?;
            Ok((seq, columns.into_op()?))
        })
        .collect()
    }

    /// Valid operations of the topic that no other valid operation depends on.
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
                "SELECT topic, seq, status, hash, author, timestamp, op_type, payload, deps, origin
                 FROM operations WHERE hash = ?1",
                [hash],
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
                    topic: topic.parse()?,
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
}

/// Databases made when they held several networks have a column saying
/// which; each network now has its own database.
fn drop_network_columns(connection: &Connection) -> Result<(), DatabaseError> {
    for table in ["topics", "operations"] {
        let has_network: bool = connection.query_row(
            &format!(
                "SELECT COUNT(*) > 0 FROM pragma_table_info('{table}') WHERE name = 'network'"
            ),
            [],
            |row| row.get(0),
        )?;
        if has_network {
            connection.execute_batch(&format!("ALTER TABLE {table} DROP COLUMN network"))?;
        }
    }
    Ok(())
}

/// Databases made before migrations don't say where an operation came from.
fn add_origin_column(connection: &Connection) -> Result<(), DatabaseError> {
    let has_origin: bool = connection.query_row(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('operations') WHERE name = 'origin'",
        [],
        |row| row.get(0),
    )?;
    if !has_origin {
        connection.execute_batch("ALTER TABLE operations ADD COLUMN origin TEXT")?;
    }
    connection.execute_batch(
        "CREATE INDEX IF NOT EXISTS operations_by_origin ON operations (topic, origin)",
    )?;
    Ok(())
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
    origin: Option<String>,
}

fn op_columns(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<OpColumns> {
    Ok(OpColumns {
        hash: row.get(first)?,
        author: row.get(first + 1)?,
        timestamp: row.get(first + 2)?,
        op_type: row.get(first + 3)?,
        payload: row.get(first + 4)?,
        deps: row.get(first + 5)?,
        origin: row.get(first + 6)?,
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
            origin: self
                .origin
                .map(|origin| serde_json::from_str::<Origin>(&origin))
                .transpose()?,
        })
    }
}

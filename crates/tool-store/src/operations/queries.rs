use rusqlite::{Connection, OptionalExtension, params};
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};

use crate::{
    ReceivedOp, Status, Topic,
    database::{DatabaseError, hex_column, not_as_written},
};

pub(crate) const SCHEMA: &str = "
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
";

pub(super) fn insert_topic(connection: &Connection, topic: &Topic) -> Result<(), DatabaseError> {
    connection.execute(
        "INSERT OR IGNORE INTO topics (topic, topic_type, key) VALUES (?1, ?2, ?3)",
        params![topic.id.to_string(), topic.topic_type, topic.key],
    )?;
    Ok(())
}

pub(super) fn topics(connection: &Connection) -> Result<Vec<Topic>, DatabaseError> {
    let mut query =
        connection.prepare("SELECT topic, topic_type, key FROM topics ORDER BY position")?;
    let rows = query.query_map([], |row| {
        Ok(Topic {
            id: hex_column(row, 0)?,
            topic_type: row.get(1)?,
            key: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn topic_type(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Option<String>, DatabaseError> {
    Ok(connection
        .query_row(
            "SELECT topic_type FROM topics WHERE topic = ?1",
            [topic.to_string()],
            |row| row.get(0),
        )
        .optional()?)
}

pub(super) fn authors(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Vec<Author>, DatabaseError> {
    let mut query = connection.prepare(
        "SELECT author FROM operations
         WHERE topic = ?1 AND status = ?2
         GROUP BY author ORDER BY MIN(position)",
    )?;
    let authors = query
        .query_map(
            params![topic.to_string(), Status::Valid.as_column()],
            |row| hex_column(row, 0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(authors)
}

pub(super) fn authors_of_every_topic(
    connection: &Connection,
) -> Result<Vec<Author>, DatabaseError> {
    let mut query = connection.prepare(
        "SELECT author FROM operations WHERE status = ?1
         GROUP BY author ORDER BY MIN(position)",
    )?;
    let authors = query
        .query_map([Status::Valid.as_column()], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(authors)
}

pub(super) fn insert_received(
    connection: &Connection,
    topic: &TopicId,
    received: &ReceivedOp,
) -> Result<(), DatabaseError> {
    let ReceivedOp { seq, deps, op } = received;
    connection.execute(
        "INSERT OR IGNORE INTO operations
         (topic, author, seq, hash, deps, op_type, payload, timestamp, status, rules, blobs)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            topic.to_string(),
            op.author.to_string(),
            seq,
            op.hash.to_string(),
            serde_json::to_string(deps)?,
            op.op_type,
            op.payload.to_string(),
            op.timestamp,
            Status::Received.as_column(),
            op.rules.to_string(),
            serde_json::to_string(&op.blobs)?,
        ],
    )?;
    Ok(())
}

/// The rules the operation at `seq` in an author's log names, if it is
/// there.
pub(super) fn rules_in_log(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    seq: u64,
) -> Result<Option<RulesHash>, DatabaseError> {
    Ok(connection
        .query_row(
            "SELECT rules FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
            params![topic.to_string(), author.to_string(), seq],
            |row| hex_column(row, 0),
        )
        .optional()?)
}

pub(super) fn set_status(
    connection: &Connection,
    hash: &OpHash,
    status: Status,
) -> Result<(), DatabaseError> {
    connection.execute(
        "UPDATE operations SET status = ?1 WHERE hash = ?2",
        params![status.as_column(), hash.to_string()],
    )?;
    Ok(())
}

/// Operations the processors have not finished with, in the order they
/// arrived.
pub(super) fn unfinished(connection: &Connection) -> Result<Vec<OpHash>, DatabaseError> {
    let mut query = connection
        .prepare("SELECT hash FROM operations WHERE status NOT IN (?1, ?2) ORDER BY position")?;
    let hashes = query
        .query_map(
            [Status::Valid.as_column(), Status::Rejected.as_column()],
            |row| hex_column(row, 0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(hashes)
}

pub(super) fn status_in_log(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    seq: u64,
) -> Result<Option<Status>, DatabaseError> {
    let column: Option<String> = connection
        .query_row(
            "SELECT status FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
            params![topic.to_string(), author.to_string(), seq],
            |row| row.get(0),
        )
        .optional()?;
    Ok(column.as_deref().map(Status::from_column))
}

/// The author's valid operations from `from_seq` on, oldest first.
pub(super) fn log_from(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    from_seq: u64,
) -> Result<Vec<(u64, Op)>, DatabaseError> {
    log_where(connection, topic, author, "seq >= ?4", params![from_seq])
}

/// The author's valid operations with a sequence number from `start` up
/// to, not including, `end`, oldest first.
pub(super) fn log_range(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    start: u64,
    end: u64,
) -> Result<Vec<(u64, Op)>, DatabaseError> {
    log_where(
        connection,
        topic,
        author,
        "seq >= ?4 AND seq < ?5",
        // SQLite's integers are signed.
        params![start, end.min(i64::MAX as u64)],
    )
}

/// The author's valid operations whose timestamp is `start` or later and
/// before `end`, in the log's order. Without a bound, that side is open.
pub(super) fn log_between_timestamps(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    start: Option<u64>,
    end: Option<u64>,
) -> Result<Vec<(u64, Op)>, DatabaseError> {
    log_where(
        connection,
        topic,
        author,
        "(?4 IS NULL OR timestamp >= ?4) AND (?5 IS NULL OR timestamp < ?5)",
        params![start, end.map(|end| end.min(i64::MAX as u64))],
    )
}

/// The author's valid operations that `also` holds for, oldest first.
/// `also` names its own parameters from `?4` on.
fn log_where(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    also: &str,
    also_params: &[&dyn rusqlite::ToSql],
) -> Result<Vec<(u64, Op)>, DatabaseError> {
    let mut query = connection.prepare(&format!(
        "SELECT {RECEIVED_OP_COLUMNS}
         FROM operations
         WHERE topic = ?1 AND author = ?2 AND status = ?3 AND {also}
         ORDER BY seq"
    ))?;
    let (topic, author) = (topic.to_string(), author.to_string());
    let valid = Status::Valid.as_column();
    let mut all_params: Vec<&dyn rusqlite::ToSql> = vec![&topic, &author, &valid];
    all_params.extend_from_slice(also_params);
    let rows = query.query_map(all_params.as_slice(), |row| {
        let ReceivedOp { seq, op, .. } = received_op(row, 0)?;
        Ok((seq, op))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// How many valid operations each author has in each topic. A valid log
/// has no gaps, so that is one past its highest sequence number.
pub(super) fn log_lengths(
    connection: &Connection,
) -> Result<Vec<(TopicId, Author, u64)>, DatabaseError> {
    let mut query = connection.prepare(
        "SELECT topic, author, MAX(seq) + 1 FROM operations
         WHERE status = ?1
         GROUP BY topic, author ORDER BY MIN(position)",
    )?;
    let rows = query.query_map([Status::Valid.as_column()], |row| {
        Ok((hex_column(row, 0)?, hex_column(row, 1)?, row.get(2)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Valid operations of the topic that no other valid operation depends
/// on.
pub(super) fn heads(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Vec<OpHash>, DatabaseError> {
    let mut query = connection.prepare(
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
            |row| hex_column(row, 0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(heads)
}

/// The operation with this hash, whatever its status.
pub(super) fn op(
    connection: &Connection,
    hash: &OpHash,
) -> Result<Option<StoredOp>, DatabaseError> {
    Ok(connection
        .query_row(
            &format!("SELECT {RECEIVED_OP_COLUMNS}, topic, status FROM operations WHERE hash = ?1"),
            [hash.to_string()],
            |row| {
                Ok(StoredOp {
                    received: received_op(row, 0)?,
                    topic: hex_column(row, 9)?,
                    status: Status::from_column(&row.get::<_, String>(10)?),
                })
            },
        )
        .optional()?)
}

pub(super) fn valid_op(
    connection: &Connection,
    hash: &OpHash,
) -> Result<Option<StoredOp>, DatabaseError> {
    Ok(op(connection, hash)?.filter(|stored| stored.status == Status::Valid))
}

/// The topic of an operation the rules have not refused that names the
/// blob.
pub(super) fn topic_naming_blob(
    connection: &Connection,
    blob: &BlobHash,
) -> Result<Option<TopicId>, DatabaseError> {
    Ok(connection
        .query_row(
            "SELECT topic FROM operations, json_each(operations.blobs)
             WHERE status != ?1 AND json_each.value = ?2 LIMIT 1",
            params![Status::Rejected.as_column(), blob.to_string()],
            |row| hex_column(row, 0),
        )
        .optional()?)
}

/// Each blob an operation the rules have not refused names, with the
/// operation's topic and author, in the order they arrived.
pub(super) fn blobs_named(
    connection: &Connection,
) -> Result<Vec<(TopicId, Author, BlobHash)>, DatabaseError> {
    let mut query = connection.prepare(
        "SELECT topic, author, json_each.value
         FROM operations, json_each(operations.blobs)
         WHERE status != ?1 ORDER BY position",
    )?;
    let rows = query.query_map([Status::Rejected.as_column()], |row| {
        Ok((
            hex_column(row, 0)?,
            hex_column(row, 1)?,
            hex_column(row, 2)?,
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) struct StoredOp {
    pub topic: TopicId,
    pub status: Status,
    pub received: ReceivedOp,
}

const RECEIVED_OP_COLUMNS: &str =
    "seq, deps, hash, author, timestamp, op_type, payload, rules, blobs";

/// The operation a row holds, its `RECEIVED_OP_COLUMNS` starting at column
/// `first`.
fn received_op(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<ReceivedOp> {
    Ok(ReceivedOp {
        seq: row.get(first)?,
        deps: json_column(row, first + 1)?,
        op: Op {
            hash: hex_column(row, first + 2)?,
            author: hex_column(row, first + 3)?,
            timestamp: row.get(first + 4)?,
            op_type: row.get(first + 5)?,
            payload: json_column(row, first + 6)?,
            rules: hex_column(row, first + 7)?,
            blobs: json_column(row, first + 8)?,
        },
    })
}

fn json_column<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> rusqlite::Result<T> {
    let written: String = row.get(index)?;
    serde_json::from_str(&written).map_err(|error| not_as_written(index, error))
}

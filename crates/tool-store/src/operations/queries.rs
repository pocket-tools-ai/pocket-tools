use rusqlite::{Connection, OptionalExtension, params};
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};

use crate::{
    ReceivedOp, Status, Topic,
    database::{DatabaseError, hex_column, hex_column_if_written, not_as_written},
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
    op_type TEXT NOT NULL,
    payload TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    -- received | valid | rejected
    status TEXT NOT NULL,
    -- The hash of the rules files it was written under, as its author says.
    rules TEXT NOT NULL,
    UNIQUE (topic, author, seq)
);
CREATE INDEX IF NOT EXISTS operations_by_time ON operations (topic, author, timestamp);
-- Who has a log in a topic, and how long it is, without reading a row.
CREATE INDEX IF NOT EXISTS operations_by_status
    ON operations (topic, status, author, seq, position);
CREATE INDEX IF NOT EXISTS operations_received
    ON operations (rules, position) WHERE status = 'received';
-- The topic's heads an operation's author had seen, in the order they gave.
CREATE TABLE IF NOT EXISTS operation_deps (
    op TEXT NOT NULL,
    place INTEGER NOT NULL,
    dep TEXT NOT NULL,
    PRIMARY KEY (op, place)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS operation_deps_by_dep ON operation_deps (dep);
CREATE TABLE IF NOT EXISTS operation_blobs (
    op TEXT NOT NULL,
    place INTEGER NOT NULL,
    blob TEXT NOT NULL,
    PRIMARY KEY (op, place)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS operation_blobs_by_blob ON operation_blobs (blob);
-- Each topic's valid operations that no other valid operation of the topic
-- depends on. Written only where an operation becomes valid.
CREATE TABLE IF NOT EXISTS heads (
    topic TEXT NOT NULL,
    position INTEGER NOT NULL,
    hash TEXT NOT NULL,
    PRIMARY KEY (topic, position)
) WITHOUT ROWID;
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
        .prepare_cached("SELECT topic_type FROM topics WHERE topic = ?1")?
        .query_row([topic.to_string()], |row| row.get(0))
        .optional()?)
}

pub(super) fn authors(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Vec<Author>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT author FROM operations
         WHERE topic = ?1 AND status = ?2
         GROUP BY author ORDER BY MIN(position)",
    )?;
    let authors = query
        .query_map(params![topic.to_string(), Status::Valid], |row| {
            hex_column(row, 0)
        })?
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
        .query_map([Status::Valid], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(authors)
}

/// Whether it was taken in: not one this device already has, nor another
/// at the same place in its author's log.
pub(super) fn insert_received(
    connection: &Connection,
    topic: &TopicId,
    received: &ReceivedOp,
) -> Result<bool, DatabaseError> {
    let ReceivedOp { seq, deps, op } = received;
    let hash = op.hash.to_string();
    let inserted = connection
        .prepare_cached(
            "INSERT OR IGNORE INTO operations
             (topic, author, seq, hash, op_type, payload, timestamp, status, rules)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            topic.to_string(),
            op.author.to_string(),
            seq,
            hash,
            op.op_type,
            op.payload.to_string(),
            op.timestamp,
            Status::Received,
            op.rules.to_string(),
        ])?;
    if inserted == 0 {
        return Ok(false);
    }
    let mut insert_dep = connection
        .prepare_cached("INSERT INTO operation_deps (op, place, dep) VALUES (?1, ?2, ?3)")?;
    for (place, dep) in deps.iter().enumerate() {
        insert_dep.execute(params![hash, place, dep.to_string()])?;
    }
    let mut insert_blob = connection
        .prepare_cached("INSERT INTO operation_blobs (op, place, blob) VALUES (?1, ?2, ?3)")?;
    for (place, blob) in op.blobs.iter().enumerate() {
        insert_blob.execute(params![hash, place, blob.to_string()])?;
    }
    Ok(true)
}

/// What validating whatever builds on an operation takes of it.
pub(super) struct BuiltOn {
    pub status: Status,
    pub rules: RulesHash,
}

/// The one before `stored` in its author's log, with nothing in it if it
/// has not arrived. Nothing at all for the first of a log.
pub(super) fn previous_in_log(
    connection: &Connection,
    stored: &StoredOp,
) -> Result<Option<Option<BuiltOn>>, DatabaseError> {
    let Some(previous_seq) = stored.seq.checked_sub(1) else {
        return Ok(None);
    };
    let previous = connection
        .prepare_cached(
            "SELECT status, rules FROM operations WHERE topic = ?1 AND author = ?2 AND seq = ?3",
        )?
        .query_row(
            params![
                stored.topic.to_string(),
                stored.op.author.to_string(),
                previous_seq
            ],
            |row| {
                Ok(BuiltOn {
                    status: row.get(0)?,
                    rules: hex_column(row, 1)?,
                })
            },
        )
        .optional()?;
    Ok(Some(previous))
}

/// Each operation `op` depends on, in the order its author gave them, with
/// nothing beside one that has not arrived.
pub(super) fn deps(
    connection: &Connection,
    op: &OpHash,
) -> Result<Vec<(OpHash, Option<BuiltOn>)>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT operation_deps.dep, operations.status, operations.rules
         FROM operation_deps LEFT JOIN operations ON operations.hash = operation_deps.dep
         WHERE operation_deps.op = ?1
         ORDER BY operation_deps.place",
    )?;
    let rows = query.query_map([op.to_string()], |row| {
        let built_on = match row.get::<_, Option<Status>>(1)? {
            Some(status) => Some(BuiltOn {
                status,
                rules: hex_column(row, 2)?,
            }),
            None => None,
        };
        Ok((hex_column(row, 0)?, built_on))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// What a valid operation depends on. Nothing for one that is not valid.
pub(super) fn deps_of_valid(
    connection: &Connection,
    op: &OpHash,
) -> Result<Option<Vec<OpHash>>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT operation_deps.dep
         FROM operations LEFT JOIN operation_deps ON operation_deps.op = operations.hash
         WHERE operations.hash = ?1 AND operations.status = ?2
         ORDER BY operation_deps.place",
    )?;
    let mut rows = query.query(params![op.to_string(), Status::Valid])?;
    let mut deps = None;
    while let Some(row) = rows.next()? {
        // One row with no dependency in it for an operation that has none.
        deps.get_or_insert_with(Vec::new)
            .extend(hex_column_if_written::<OpHash>(row, 0)?);
    }
    Ok(deps)
}

/// Writes the final status of an operation that was waiting for it, which
/// nothing else writes.
pub(super) fn set_final_status(
    connection: &Connection,
    hash: &OpHash,
    status: Status,
) -> Result<(), DatabaseError> {
    let hash = hash.to_string();
    connection
        .prepare_cached("UPDATE operations SET status = ?1 WHERE hash = ?2")?
        .execute(params![status, hash])?;
    if status == Status::Valid {
        // Everything it depends on was valid before it, so nothing valid
        // depends on it yet: it is a head, and what it depends on in its
        // topic no longer is.
        connection
            .prepare_cached(
                "DELETE FROM heads
                 WHERE topic = (SELECT topic FROM operations WHERE hash = ?1)
                   AND hash IN (SELECT dep FROM operation_deps WHERE op = ?1)",
            )?
            .execute([&hash])?;
        connection
            .prepare_cached(
                "INSERT INTO heads (topic, position, hash)
                 SELECT topic, position, hash FROM operations WHERE hash = ?1",
            )?
            .execute([&hash])?;
    }
    Ok(())
}

/// Operations that still wait for their final status and name these rules,
/// in the order they arrived.
pub(super) fn held_naming(
    connection: &Connection,
    rules: &RulesHash,
) -> Result<Vec<OpHash>, DatabaseError> {
    // Spelled as the `operations_received` index is, so it answers this.
    let mut query = connection.prepare_cached(
        "SELECT hash FROM operations
         WHERE status = 'received' AND rules = ?1 ORDER BY position",
    )?;
    let hashes = query
        .query_map([rules.to_string()], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(hashes)
}

/// The operations that build on `stored`, in the order they arrived: the
/// next in its author's log, and those that depend on it.
pub(super) fn building_on(
    connection: &Connection,
    stored: &StoredOp,
) -> Result<Vec<OpHash>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT hash, position FROM operations
         WHERE topic = ?1 AND author = ?2 AND seq = ?3 + 1
         UNION
         SELECT operations.hash, operations.position
         FROM operation_deps JOIN operations ON operations.hash = operation_deps.op
         WHERE operation_deps.dep = ?4
         ORDER BY 2",
    )?;
    let hashes = query
        .query_map(
            params![
                stored.topic.to_string(),
                stored.op.author.to_string(),
                stored.seq,
                stored.op.hash.to_string()
            ],
            |row| hex_column(row, 0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(hashes)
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
    let mut query = connection.prepare_cached(&format!(
        "SELECT {OP_COLUMNS}
         FROM operations
         WHERE topic = ?1 AND author = ?2 AND status = ?3 AND {also}
         ORDER BY seq"
    ))?;
    let (topic, author) = (topic.to_string(), author.to_string());
    let mut all_params: Vec<&dyn rusqlite::ToSql> = vec![&topic, &author, &Status::Valid];
    all_params.extend_from_slice(also_params);
    let rows = query.query_map(all_params.as_slice(), |row| logged_op(row, 0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Each author with a valid operation in the topic and how many they have.
/// A valid log has no gaps, so that is one past its highest sequence number.
pub(super) fn log_lengths(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Vec<(Author, u64)>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT author, MAX(seq) + 1 FROM operations
         WHERE topic = ?1 AND status = ?2
         GROUP BY author ORDER BY MIN(position)",
    )?;
    let rows = query.query_map(params![topic.to_string(), Status::Valid], |row| {
        Ok((hex_column(row, 0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(super) fn heads(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Vec<OpHash>, DatabaseError> {
    let mut query =
        connection.prepare_cached("SELECT hash FROM heads WHERE topic = ?1 ORDER BY position")?;
    let heads = query
        .query_map([topic.to_string()], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(heads)
}

/// The operation with this hash, whatever its status.
pub(super) fn op(
    connection: &Connection,
    hash: &OpHash,
) -> Result<Option<StoredOp>, DatabaseError> {
    Ok(connection
        .prepare_cached(&format!(
            "SELECT {OP_COLUMNS}, topic, status FROM operations WHERE hash = ?1"
        ))?
        .query_row([hash.to_string()], |row| {
            let (seq, op) = logged_op(row, 0)?;
            Ok(StoredOp {
                topic: hex_column(row, 8)?,
                status: row.get(9)?,
                seq,
                op,
            })
        })
        .optional()?)
}

pub(super) fn valid_op(
    connection: &Connection,
    hash: &OpHash,
) -> Result<Option<StoredOp>, DatabaseError> {
    Ok(op(connection, hash)?.filter(|stored| stored.status == Status::Valid))
}

/// The topic of the first operation to arrive that names the blob and the
/// rules have not refused.
pub(super) fn topic_naming_blob(
    connection: &Connection,
    blob: &BlobHash,
) -> Result<Option<TopicId>, DatabaseError> {
    Ok(connection
        .prepare_cached(
            "SELECT operations.topic
             FROM operation_blobs JOIN operations ON operations.hash = operation_blobs.op
             WHERE operation_blobs.blob = ?1 AND operations.status != ?2
             ORDER BY operations.position LIMIT 1",
        )?
        .query_row(params![blob.to_string(), Status::Rejected], |row| {
            hex_column(row, 0)
        })
        .optional()?)
}

/// Each blob an operation the rules have not refused names, with the
/// operation's topic and author, in the order they arrived.
pub(super) fn blobs_named(
    connection: &Connection,
) -> Result<Vec<(TopicId, Author, BlobHash)>, DatabaseError> {
    let mut query = connection.prepare_cached(
        "SELECT operations.topic, operations.author, operation_blobs.blob
         FROM operation_blobs JOIN operations ON operations.hash = operation_blobs.op
         WHERE operations.status != ?1
         ORDER BY operations.position, operation_blobs.place",
    )?;
    let rows = query.query_map([Status::Rejected], |row| {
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
    /// Its position in its author's log.
    pub seq: u64,
    pub op: Op,
}

const OP_COLUMNS: &str = "seq, hash, author, timestamp, op_type, payload, rules,
    (SELECT group_concat(blob, ',' ORDER BY place) FROM operation_blobs WHERE op = operations.hash)";

/// The operation a row holds with its position in its author's log, its
/// `OP_COLUMNS` starting at column `first`.
fn logged_op(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<(u64, Op)> {
    let payload: String = row.get(first + 5)?;
    let blobs: Option<String> = row.get(first + 7)?;
    let op = Op {
        hash: hex_column(row, first + 1)?,
        author: hex_column(row, first + 2)?,
        timestamp: row.get(first + 3)?,
        op_type: row.get(first + 4)?,
        payload: serde_json::from_str(&payload)
            .map_err(|error| not_as_written(first + 5, error))?,
        rules: hex_column(row, first + 6)?,
        blobs: blobs
            .iter()
            .flat_map(|blobs| blobs.split(','))
            .map(|blob| {
                blob.parse()
                    .map_err(|error| not_as_written(first + 7, error))
            })
            .collect::<Result<_, _>>()?,
    };
    Ok((row.get(first)?, op))
}

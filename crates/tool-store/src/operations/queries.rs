use rusqlite::{Connection, OptionalExtension, params};
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId, WrittenOp};

use crate::{
    ReceivedOp, Status,
    database::{corrupt_column_error, hex_column},
};

pub(crate) const SCHEMA: &str = "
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
    -- The operation its rules named and this device can't answer for yet,
    -- while it waits for it.
    waits_for TEXT
);
-- Not unique: an author who signs two operations at one place in their log
-- forks it, and both are kept to be refused.
CREATE INDEX IF NOT EXISTS operations_in_log ON operations (topic, author, seq);
CREATE INDEX IF NOT EXISTS operations_by_time ON operations (topic, author, timestamp);
-- Who has a log in a topic, and how long it is, without reading a row.
CREATE INDEX IF NOT EXISTS operations_by_status
    ON operations (topic, status, author, seq, position);
CREATE INDEX IF NOT EXISTS operations_received
    ON operations (rules, position) WHERE status = 'received';
CREATE INDEX IF NOT EXISTS operations_waiting
    ON operations (waits_for, position) WHERE waits_for IS NOT NULL;
CREATE TABLE IF NOT EXISTS operation_blobs (
    op TEXT NOT NULL,
    place INTEGER NOT NULL,
    blob TEXT NOT NULL,
    PRIMARY KEY (op, place)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS operation_blobs_by_blob ON operation_blobs (blob);
";

pub(crate) fn authors(connection: &Connection, topic: &TopicId) -> rusqlite::Result<Vec<Author>> {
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

pub(crate) fn authors_of_every_topic(connection: &Connection) -> rusqlite::Result<Vec<Author>> {
    let mut query = connection.prepare(
        "SELECT author FROM operations WHERE status = ?1
         GROUP BY author ORDER BY MIN(position)",
    )?;
    let authors = query
        .query_map([Status::Valid], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(authors)
}

/// False for one this device already has.
pub(crate) fn insert_received(
    connection: &Connection,
    topic: &TopicId,
    received: &ReceivedOp,
) -> rusqlite::Result<bool> {
    let ReceivedOp { seq, op } = received;
    let hash = op.hash.to_string();
    let inserted = connection
        .prepare_cached(
            "INSERT OR IGNORE INTO operations
             (topic, author, seq, hash, op_type, payload, timestamp, status, rules)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            topic.to_string(),
            op.written.author.to_string(),
            seq,
            hash,
            op.written.op_type,
            op.written.payload.to_string(),
            op.timestamp,
            Status::Received,
            op.written.rules.to_string(),
        ])?;
    if inserted == 0 {
        return Ok(false);
    }
    let mut insert_blob = connection
        .prepare_cached("INSERT INTO operation_blobs (op, place, blob) VALUES (?1, ?2, ?3)")?;
    for (place, blob) in op.written.blobs.iter().enumerate() {
        insert_blob.execute(params![hash, place, blob.to_string()])?;
    }
    Ok(true)
}

pub(crate) struct StatusAndRules {
    pub status: Status,
    pub rules: RulesHash,
}

/// More than one where the author forked the log.
pub(crate) fn ops_at_seq(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    seq: u64,
) -> rusqlite::Result<Vec<(OpHash, StatusAndRules)>> {
    let mut query = connection.prepare_cached(
        "SELECT hash, status, rules FROM operations
         WHERE topic = ?1 AND author = ?2 AND seq = ?3 ORDER BY position",
    )?;
    let rows = query.query_map(params![topic.to_string(), author.to_string(), seq], |row| {
        Ok((
            hex_column(row, 0)?,
            StatusAndRules {
                status: row.get(1)?,
                rules: hex_column(row, 2)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// None for the first of a log, empty if the one before has not arrived.
pub(crate) fn previous_in_log(
    connection: &Connection,
    stored: &StoredOp,
) -> rusqlite::Result<Option<Vec<StatusAndRules>>> {
    let Some(previous_seq) = stored.seq.checked_sub(1) else {
        return Ok(None);
    };
    let previous = ops_at_seq(
        connection,
        &stored.topic,
        &stored.op.written.author,
        previous_seq,
    )?;
    Ok(Some(
        previous
            .into_iter()
            .map(|(_, previous_op)| previous_op)
            .collect(),
    ))
}

/// Whatever its status. Where the log forks there, one that is not valid.
pub(crate) fn newest_in_log(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
) -> rusqlite::Result<Option<StatusAndRules>> {
    Ok(connection
        .prepare_cached(
            "SELECT status, rules FROM operations WHERE topic = ?1 AND author = ?2
             ORDER BY seq DESC, status = ?3 LIMIT 1",
        )?
        .query_row(
            params![topic.to_string(), author.to_string(), Status::Valid],
            |row| {
                Ok(StatusAndRules {
                    status: row.get(0)?,
                    rules: hex_column(row, 1)?,
                })
            },
        )
        .optional()?)
}

fn set_status(connection: &Connection, hash: &OpHash, status: Status) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE operations SET status = ?1, waits_for = NULL WHERE hash = ?2")?
        .execute(params![status, hash.to_string()])?;
    Ok(())
}

pub(crate) fn set_rejected(connection: &Connection, hash: &OpHash) -> rusqlite::Result<()> {
    set_status(connection, hash, Status::Rejected)
}

pub(crate) fn set_valid(connection: &Connection, hash: &OpHash) -> rusqlite::Result<()> {
    set_status(connection, hash, Status::Valid)
}

pub(crate) fn set_waiting_for(
    connection: &Connection,
    hash: &OpHash,
    missing: &OpHash,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE operations SET waits_for = ?1 WHERE hash = ?2")?
        .execute(params![missing.to_string(), hash.to_string()])?;
    Ok(())
}

/// Not those waiting for an operation their rules named: the rules arriving
/// again changes nothing for them.
pub(crate) fn waiting_for_rules(
    connection: &Connection,
    rules: &RulesHash,
) -> rusqlite::Result<Vec<OpHash>> {
    // Spelled as the `operations_received` index is, so it answers this.
    let mut query = connection.prepare_cached(
        "SELECT hash FROM operations
         WHERE status = 'received' AND rules = ?1 AND waits_for IS NULL ORDER BY position",
    )?;
    let hashes = query
        .query_map([rules.to_string()], |row| hex_column(row, 0))?
        .collect::<Result<_, _>>()?;
    Ok(hashes)
}

/// One of another topic that named `stored` waits on: no rule is answered with
/// another topic's operation.
pub(crate) fn dependents_of(
    connection: &Connection,
    stored: &StoredOp,
) -> rusqlite::Result<Vec<OpHash>> {
    let mut query = connection.prepare_cached(
        "SELECT hash, position FROM operations
         WHERE topic = ?1 AND author = ?2 AND seq = ?3 + 1
         UNION
         SELECT hash, position FROM operations WHERE waits_for = ?4 AND topic = ?1
         ORDER BY 2",
    )?;
    let hashes = query
        .query_map(
            params![
                stored.topic.to_string(),
                stored.op.written.author.to_string(),
                stored.seq,
                stored.op.hash.to_string()
            ],
            |row| hex_column(row, 0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(hashes)
}

pub(crate) fn log_range(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    start: u64,
    end: u64,
) -> rusqlite::Result<Vec<(u64, Op)>> {
    log_where(
        connection,
        topic,
        author,
        "seq >= ?4 AND seq < ?5",
        // SQLite's integers are signed.
        params![start, end.min(i64::MAX as u64)],
    )
}

pub(crate) fn log_between_timestamps(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    start: Option<u64>,
    end: Option<u64>,
) -> rusqlite::Result<Vec<(u64, Op)>> {
    log_where(
        connection,
        topic,
        author,
        "(?4 IS NULL OR timestamp >= ?4) AND (?5 IS NULL OR timestamp < ?5)",
        params![start, end.map(|end| end.min(i64::MAX as u64))],
    )
}

/// `also` names its own parameters from `?4` on.
fn log_where(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
    also: &str,
    also_params: &[&dyn rusqlite::ToSql],
) -> rusqlite::Result<Vec<(u64, Op)>> {
    let mut query = connection.prepare_cached(&format!(
        "SELECT {OP_COLUMNS}
         FROM operations
         WHERE topic = ?1 AND author = ?2 AND status = ?3 AND {also}
         ORDER BY seq"
    ))?;
    let (topic, author) = (topic.to_string(), author.to_string());
    let mut all_params: Vec<&dyn rusqlite::ToSql> = vec![&topic, &author, &Status::Valid];
    all_params.extend_from_slice(also_params);
    let rows = query.query_map(all_params.as_slice(), logged_op)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// A valid log has no gaps, so `MAX(seq) + 1` is its length.
pub(crate) fn log_lengths(
    connection: &Connection,
    topic: &TopicId,
) -> rusqlite::Result<Vec<(Author, u64)>> {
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

pub(crate) fn op(connection: &Connection, hash: &OpHash) -> rusqlite::Result<Option<StoredOp>> {
    Ok(connection
        .prepare_cached(&format!(
            "SELECT {OP_COLUMNS}, topic, status FROM operations WHERE hash = ?1"
        ))?
        .query_row([hash.to_string()], |row| {
            let (seq, op) = logged_op(row)?;
            Ok(StoredOp {
                topic: hex_column(row, 8)?,
                status: row.get(9)?,
                seq,
                op,
            })
        })
        .optional()?)
}

pub(crate) fn topic_naming_blob(
    connection: &Connection,
    blob: &BlobHash,
) -> rusqlite::Result<Option<TopicId>> {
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

pub(crate) fn list_blobs_named_by_ops(
    connection: &Connection,
) -> rusqlite::Result<Vec<(TopicId, Author, BlobHash)>> {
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
    pub seq: u64,
    pub op: Op,
}

const OP_COLUMNS: &str = "seq, hash, author, timestamp, op_type, payload, rules,
    (SELECT group_concat(blob, ',' ORDER BY place) FROM operation_blobs WHERE op = operations.hash)";

fn logged_op(row: &rusqlite::Row<'_>) -> rusqlite::Result<(u64, Op)> {
    let payload: String = row.get(5)?;
    let blobs: Option<String> = row.get(7)?;
    let op = Op {
        hash: hex_column(row, 1)?,
        timestamp: row.get(3)?,
        written: WrittenOp {
            author: hex_column(row, 2)?,
            op_type: row.get(4)?,
            payload: serde_json::from_str(&payload)
                .map_err(|error| corrupt_column_error(5, error))?,
            rules: hex_column(row, 6)?,
            blobs: blobs
                .iter()
                .flat_map(|blobs| blobs.split(','))
                .map(|blob| blob.parse().map_err(|error| corrupt_column_error(7, error)))
                .collect::<Result<_, _>>()?,
        },
    };
    Ok((row.get(0)?, op))
}

pub(crate) fn next_seq(
    connection: &Connection,
    topic: &TopicId,
    author: &Author,
) -> rusqlite::Result<u64> {
    Ok(connection.query_row(
        "SELECT COALESCE(MAX(seq) + 1, 0) FROM operations WHERE topic = ?1 AND author = ?2",
        [topic.to_string(), author.to_string()],
        |row| row.get(0),
    )?)
}

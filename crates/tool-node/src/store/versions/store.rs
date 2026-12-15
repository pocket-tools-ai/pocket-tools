use std::{collections::HashMap, sync::Arc};

use rusqlite::{Connection, OptionalExtension, Row, params};
use tokio::sync::broadcast;
use tool::{BlobHash, BundleHash, Genesis, Op, RulesHash, Tool};

use super::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, RequestState, VERSION_OP_TYPE, Version,
    VersionOp, VersionRejection, VersionsEvent,
};
use crate::store::{
    Rejection, Status, StoreError,
    database::{DatabaseError, SharedDatabase},
};

/// What is none of the three kinds the versions topic takes: kept, refused,
/// so that whatever its author writes after it is refused too.
const MALFORMED: &str = "malformed";

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS version_ops (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    hash TEXT NOT NULL UNIQUE,
    author TEXT NOT NULL,
    seq INTEGER NOT NULL,
    timestamp INTEGER NOT NULL,
    -- received | valid | rejected
    status TEXT NOT NULL,
    -- version | change-request | decline | malformed
    kind TEXT NOT NULL,
    bundle TEXT,
    rules TEXT,
    -- The change request a version accepts or a decline turns down, or the
    -- version a change request was made on.
    refers_to TEXT,
    UNIQUE (author, seq)
);
";

/// Past these, whoever listens too slowly misses some: it then reads the
/// versions and the change requests again.
const EVENTS_KEPT: usize = 64;

/// The tool's versions topic on this device: what its author published and
/// what others asked for, each validated by the app's own rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct VersionsStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
    events: broadcast::Sender<VersionsEvent>,
}

/// One operation of the versions topic, as kept.
struct Stored {
    hash: String,
    author: String,
    seq: u64,
    timestamp: u64,
    status: Status,
    /// `None` for what is malformed.
    op: Option<VersionOp>,
}

impl Stored {
    fn version(self) -> Option<Version> {
        match self.op? {
            VersionOp::Version {
                bundle,
                rules,
                accepts,
            } => Some(Version {
                hash: self.hash,
                bundle,
                rules,
                accepts,
            }),
            _ => None,
        }
    }

    fn change_request(self, state: RequestState) -> Option<ChangeRequest> {
        match self.op? {
            VersionOp::ChangeRequest {
                bundle,
                rules,
                based_on,
            } => Some(ChangeRequest {
                hash: self.hash,
                author: self.author,
                timestamp: self.timestamp,
                bundle,
                rules,
                based_on,
                state,
            }),
            _ => None,
        }
    }
}

const COLUMNS: &str = "hash, author, seq, timestamp, status, kind, bundle, rules, refers_to";

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let bundle: Option<String> = row.get(6)?;
    let rules: Option<String> = row.get(7)?;
    let refers_to: Option<String> = row.get(8)?;
    let bundle = bundle.and_then(|bundle| bundle.parse::<BundleHash>().ok());
    let rules = rules.and_then(|rules| rules.parse::<RulesHash>().ok());
    let op = match (kind.as_str(), bundle, rules, refers_to) {
        (VERSION_OP_TYPE, Some(bundle), Some(rules), accepts) => Some(VersionOp::Version {
            bundle,
            rules,
            accepts,
        }),
        (CHANGE_REQUEST_OP_TYPE, Some(bundle), Some(rules), Some(based_on)) => {
            Some(VersionOp::ChangeRequest {
                bundle,
                rules,
                based_on,
            })
        }
        (DECLINE_OP_TYPE, _, _, Some(declines)) => Some(VersionOp::Decline { declines }),
        _ => None,
    };
    Ok(Stored {
        hash: row.get(0)?,
        author: row.get(1)?,
        seq: row.get(2)?,
        timestamp: row.get(3)?,
        status: Status::from_column(&row.get::<_, String>(4)?),
        op,
    })
}

fn list(
    connection: &Connection,
    which: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Vec<Stored>, DatabaseError> {
    let mut query =
        connection.prepare(&format!("SELECT {COLUMNS} FROM version_ops WHERE {which}"))?;
    let rows = query.query_map(params, stored)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn with_hash(connection: &Connection, hash: &str) -> Result<Option<Stored>, DatabaseError> {
    Ok(connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM version_ops WHERE hash = ?1"),
            [hash],
            stored,
        )
        .optional()?)
}

fn valid_with_hash(connection: &Connection, hash: &str) -> Result<Option<Stored>, DatabaseError> {
    Ok(with_hash(connection, hash)?.filter(|stored| stored.status == Status::Valid))
}

fn status_in_log(
    connection: &Connection,
    author: &str,
    seq: u64,
) -> Result<Option<Status>, DatabaseError> {
    let column: Option<String> = connection
        .query_row(
            "SELECT status FROM version_ops WHERE author = ?1 AND seq = ?2",
            params![author, seq],
            |row| row.get(0),
        )
        .optional()?;
    Ok(column.as_deref().map(Status::from_column))
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
fn published(connection: &Connection, genesis: &Genesis) -> Result<Vec<Version>, DatabaseError> {
    let versions = list(
        connection,
        "author = ?1 AND status = ?2 AND kind = ?3 ORDER BY seq",
        params![genesis.author, Status::Valid.as_column(), VERSION_OP_TYPE],
    )?;
    Ok(versions.into_iter().filter_map(Stored::version).collect())
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here.
pub(crate) fn rules_in_order(
    connection: &Connection,
    genesis: &Genesis,
) -> Result<Vec<RulesHash>, DatabaseError> {
    let mut rules: Vec<RulesHash> = Vec::new();
    for version in published(connection, genesis)? {
        if rules.last() != Some(&version.rules) {
            rules.push(version.rules);
        }
    }
    Ok(rules)
}

/// Whether this device can write: the author has published a version with
/// the rules of the bundle it runs, which is what it writes under.
pub(crate) fn can_write(connection: &Connection, tool: &Tool) -> Result<bool, DatabaseError> {
    let Some(genesis) = tool.genesis() else {
        return Ok(false);
    };
    Ok(rules_in_order(connection, genesis)?.contains(&tool.rules_hash()))
}

/// The author's answer to each change request they answered.
fn answers(
    connection: &Connection,
    genesis: &Genesis,
) -> Result<HashMap<String, RequestState>, DatabaseError> {
    let answered = list(
        connection,
        "author = ?1 AND status = ?2 AND refers_to IS NOT NULL",
        params![genesis.author, Status::Valid.as_column()],
    )?;
    Ok(answered
        .into_iter()
        .filter_map(|stored| match stored.op? {
            VersionOp::Version {
                accepts: Some(request),
                ..
            } => Some((request, RequestState::Accepted)),
            VersionOp::Decline { declines } => Some((declines, RequestState::Declined)),
            _ => None,
        })
        .collect())
}

/// Whether `hash` is a change request the author has not answered.
fn is_a_waiting_request(
    connection: &Connection,
    genesis: &Genesis,
    hash: &str,
) -> Result<bool, DatabaseError> {
    let is_a_request = valid_with_hash(connection, hash)?
        .is_some_and(|stored| matches!(stored.op, Some(VersionOp::ChangeRequest { .. })));
    Ok(is_a_request && !answers(connection, genesis)?.contains_key(hash))
}

/// The app's rules for the versions topic. The tool's genesis names its
/// author, who alone publishes versions, and the rules it began with, which
/// the first version must have: so a tool's network can only begin one way.
/// And rules never come back once replaced: each set has one place in the
/// tool's past, which is how the rules an operation names say when it was
/// written. Anyone else may only ask for changes, made on a version this
/// device has. For a received operation, called once everything before it
/// in its author's log is valid, so the versions this device has are the
/// ones before it.
fn validate(
    connection: &Connection,
    genesis: &Genesis,
    author: &str,
    op: &VersionOp,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    let by_the_author = author == genesis.author;
    match op {
        VersionOp::ChangeRequest { based_on, .. } => {
            if by_the_author {
                return Ok(Err(VersionRejection::AuthorAsks));
            }
            let on_a_version = valid_with_hash(connection, based_on)?.is_some_and(|stored| {
                stored.author == genesis.author
                    && matches!(stored.op, Some(VersionOp::Version { .. }))
            });
            if !on_a_version {
                return Ok(Err(VersionRejection::NotBasedOnAVersion));
            }
        }
        VersionOp::Decline { declines } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            if !is_a_waiting_request(connection, genesis, declines)? {
                return Ok(Err(VersionRejection::AnswersNothing));
            }
        }
        VersionOp::Version { rules, accepts, .. } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            let in_order = rules_in_order(connection, genesis)?;
            if in_order.is_empty() && *rules != genesis.rules {
                return Ok(Err(VersionRejection::NotTheGenesisRules));
            }
            if in_order.last() != Some(rules) && in_order.contains(rules) {
                return Ok(Err(VersionRejection::RulesCameBack));
            }
            if let Some(accepted) = accepts
                && !is_a_waiting_request(connection, genesis, accepted)?
            {
                return Ok(Err(VersionRejection::AnswersNothing));
            }
        }
    }
    Ok(Ok(()))
}

/// A received operation's final status, if it can have one yet: nothing is
/// validated before what it builds on has been, and nothing built on what
/// was refused gets through.
fn final_status(
    connection: &Connection,
    genesis: &Genesis,
    received: &Stored,
) -> Result<Option<Status>, DatabaseError> {
    let Some(op) = &received.op else {
        return Ok(Some(Status::Rejected));
    };
    let mut builds_on = Vec::new();
    if received.seq > 0 {
        builds_on.push(status_in_log(
            connection,
            &received.author,
            received.seq - 1,
        )?);
    }
    if let Some(referred) = op.refers_to() {
        builds_on.push(with_hash(connection, referred)?.map(|stored| stored.status));
    }
    if builds_on.contains(&Some(Status::Rejected)) {
        return Ok(Some(Status::Rejected));
    }
    if builds_on
        .iter()
        .any(|status| *status != Some(Status::Valid))
    {
        return Ok(None);
    }
    Ok(Some(
        match validate(connection, genesis, &received.author, op)? {
            Ok(()) => Status::Valid,
            Err(_) => Status::Rejected,
        },
    ))
}

/// Validates every received operation that can be, again and again while
/// that lets others be. Gives those that became valid, in the order they
/// did.
fn validate_pending(
    connection: &Connection,
    genesis: &Genesis,
) -> Result<Vec<Stored>, DatabaseError> {
    let mut became_valid = Vec::new();
    loop {
        let mut any_became_final = false;
        let pending = list(
            connection,
            "status = ?1 ORDER BY position",
            params![Status::Received.as_column()],
        )?;
        for mut received in pending {
            let Some(status) = final_status(connection, genesis, &received)? else {
                continue;
            };
            connection.execute(
                "UPDATE version_ops SET status = ?1 WHERE hash = ?2",
                [status.as_column(), received.hash.as_str()],
            )?;
            any_became_final = true;
            if status == Status::Valid {
                received.status = status;
                became_valid.push(received);
            }
        }
        if !any_became_final {
            return Ok(became_valid);
        }
    }
}

fn event(became_valid: Stored) -> Option<VersionsEvent> {
    match &became_valid.op {
        Some(VersionOp::Version { .. }) => {
            became_valid.version().map(VersionsEvent::VersionPublished)
        }
        Some(VersionOp::ChangeRequest { .. }) => became_valid
            .change_request(RequestState::Waiting)
            .map(VersionsEvent::ChangeRequested),
        Some(VersionOp::Decline { declines }) => Some(VersionsEvent::ChangeRequestDeclined {
            request: declines.clone(),
        }),
        None => None,
    }
}

impl VersionsStore {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Result<Self, StoreError> {
        let store = VersionsStore {
            tool,
            database,
            events: broadcast::channel(EVENTS_KEPT).0,
        };
        // The app may have stopped with operations half validated. Nobody
        // listens yet: what becomes valid here is read like the rest.
        validate_pending(&store.database.lock().connection, store.genesis())?;
        Ok(store)
    }

    fn genesis(&self) -> &Genesis {
        self.tool
            .genesis()
            .expect("a store is only made for a tool that is someone's")
    }

    /// Every version the author published that this device has, oldest first.
    pub fn published(&self) -> Result<Vec<Version>, StoreError> {
        Ok(published(&self.database.lock().connection, self.genesis())?)
    }

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        let database = self.database.lock();
        let answers = answers(&database.connection, self.genesis())?;
        let requests = list(
            &database.connection,
            "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
            params![Status::Valid.as_column(), CHANGE_REQUEST_OP_TYPE],
        )?;
        Ok(requests
            .into_iter()
            .filter_map(|stored| {
                let state = answers.get(&stored.hash).copied().unwrap_or_default();
                stored.change_request(state)
            })
            .collect())
    }

    /// Each version, change request and decline that becomes valid from now
    /// on. What is there already is read with `published` and
    /// `change_requests`.
    pub fn events(&self) -> broadcast::Receiver<VersionsEvent> {
        self.events.subscribe()
    }

    /// Whether this device can write: the author has published a version
    /// with the rules of the bundle it runs, which is what it writes under.
    /// Not until the author's versions arrive, and never if the author
    /// didn't publish these rules.
    pub fn can_write(&self) -> Result<bool, StoreError> {
        Ok(can_write(&self.database.lock().connection, &self.tool)?)
    }

    /// Validates what `author` is about to publish in the versions topic,
    /// before it is signed: once it is in their log it can't be taken back,
    /// and everything they write after a refused operation is refused too.
    pub fn validate_draft(&self, author: &str, draft: &VersionOp) -> Result<(), StoreError> {
        let database = self.database.lock();
        validate(&database.connection, self.genesis(), author, draft)?
            .map_err(|rejection| StoreError::Rejected(Rejection::from(rejection)))
    }

    /// Takes in an operation of the versions topic, whoever published it and
    /// in whatever order it arrives, and validates everything that was
    /// waiting for it. What becomes valid is announced. Says whether the
    /// author's versions changed. An operation this device already has
    /// changes nothing.
    pub(crate) fn receive(&self, seq: u64, op: &Op) -> Result<bool, StoreError> {
        let became_valid = {
            let database = self.database.lock();
            let version_op = VersionOp::of(op);
            let (status, kind) = match &version_op {
                Some(version_op) => (Status::Received, version_op.op_type()),
                None => (Status::Rejected, MALFORMED),
            };
            let (bundle, rules) = match &version_op {
                Some(
                    VersionOp::Version { bundle, rules, .. }
                    | VersionOp::ChangeRequest { bundle, rules, .. },
                ) => (Some(bundle.to_string()), Some(rules.to_string())),
                _ => (None, None),
            };
            let refers_to = version_op.as_ref().and_then(VersionOp::refers_to);
            database.connection.execute(
                "INSERT OR IGNORE INTO version_ops
                 (hash, author, seq, timestamp, status, kind, bundle, rules, refers_to)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    op.hash,
                    op.author,
                    seq,
                    op.timestamp,
                    status.as_column(),
                    kind,
                    bundle,
                    rules,
                    refers_to,
                ],
            )?;
            validate_pending(&database.connection, self.genesis())?
        };
        let mut versions_changed = false;
        for stored in became_valid {
            versions_changed |= matches!(stored.op, Some(VersionOp::Version { .. }));
            if let Some(event) = event(stored) {
                // Nobody may be listening.
                let _ = self.events.send(event);
            }
        }
        Ok(versions_changed)
    }

    /// Whether an operation the app's rules have not refused names the
    /// bundle: only those are served.
    pub(crate) fn names_bundle(&self, bundle: &BlobHash) -> Result<bool, StoreError> {
        Ok(self.database.lock().connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM version_ops WHERE status != ?1 AND bundle = ?2)",
            params![Status::Rejected.as_column(), bundle.to_string()],
            |row| row.get(0),
        )?)
    }

    /// The bundles the author's operations name, from `from` on, up to the
    /// first operation this device does not have.
    pub(crate) fn bundles_in_log(
        &self,
        author: &str,
        from: u64,
    ) -> Result<Vec<BundleHash>, StoreError> {
        let database = self.database.lock();
        let log = list(
            &database.connection,
            "author = ?1 AND seq >= ?2 ORDER BY seq",
            params![author, from],
        )?;
        let mut bundles = Vec::new();
        for (expected, stored) in (from..).zip(log) {
            if stored.seq != expected {
                break;
            }
            bundles.extend(stored.op.and_then(|op| op.bundle()));
        }
        Ok(bundles)
    }

    /// Every valid version and change request, with who wrote it: each
    /// names a bundle.
    pub(crate) fn naming_bundles(&self) -> Result<Vec<NamesBundle>, StoreError> {
        let database = self.database.lock();
        let valid = list(
            &database.connection,
            "status = ?1 AND bundle IS NOT NULL ORDER BY position",
            params![Status::Valid.as_column()],
        )?;
        Ok(valid
            .into_iter()
            .filter_map(|stored| {
                let op = stored.op?;
                Some(NamesBundle {
                    hash: stored.hash,
                    author: stored.author,
                    bundle: op.bundle()?,
                    is_a_version: matches!(op, VersionOp::Version { .. }),
                })
            })
            .collect())
    }

    /// Everyone with a valid operation in the versions topic.
    pub(crate) fn authors(&self) -> Result<Vec<String>, StoreError> {
        let database = self.database.lock();
        let mut query = database.connection.prepare(
            "SELECT author FROM version_ops WHERE status = ?1
             GROUP BY author ORDER BY MIN(position)",
        )?;
        let authors = query
            .query_map([Status::Valid.as_column()], |row| row.get(0))?
            .collect::<Result<_, _>>()
            .map_err(DatabaseError::from)?;
        Ok(authors)
    }
}

/// A valid operation of the versions topic that names a bundle.
pub(crate) struct NamesBundle {
    pub hash: String,
    pub author: String,
    pub bundle: BundleHash,
    /// Otherwise, a change request.
    pub is_a_version: bool,
}

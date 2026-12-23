use std::{collections::HashMap, sync::Arc};

use rusqlite::{Connection, OptionalExtension, Row, params};
use tool::{Author, BundleHash, Genesis, OpHash, RulesHash, Tool, tool_name};

use super::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, ReceivedVersionOp, RequestState,
    VERSION_OP_TYPE, Version, VersionOp, VersionRejection,
};
use crate::{
    Rejection, Status, StoreError, StoreEvent,
    database::{SharedDatabase, hex_column, hex_column_if_written, not_as_written},
    held::{HeldOps, Verdict, validate_woken},
};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS version_ops (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    hash TEXT NOT NULL UNIQUE,
    author TEXT NOT NULL,
    seq INTEGER NOT NULL,
    timestamp INTEGER NOT NULL,
    -- received | valid | rejected
    status TEXT NOT NULL,
    -- version | change-request | decline
    kind TEXT NOT NULL,
    name TEXT,
    bundle TEXT,
    rules TEXT,
    -- The change request a version accepts or a decline turns down, or the
    -- version a change request was made on.
    refers_to TEXT
);
-- Not unique: an author who signs two operations at one place in their log
-- forks it, and both are kept to be refused.
CREATE INDEX IF NOT EXISTS version_ops_in_log ON version_ops (author, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_what_they_refer_to ON version_ops (refers_to);
";

/// The tool's versions topic on this device: what its author published and
/// what others asked for, each validated by the app's own rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct VersionsStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
}

/// One operation of the versions topic, as kept.
struct Stored {
    received: ReceivedVersionOp,
    status: Status,
}

impl ReceivedVersionOp {
    fn version(&self) -> Option<Version> {
        match &self.op {
            VersionOp::Version {
                name,
                bundle,
                rules,
                accepts,
            } => Some(Version {
                hash: self.hash,
                name: name.clone(),
                bundle: *bundle,
                rules: *rules,
                accepts: *accepts,
            }),
            _ => None,
        }
    }

    fn change_request(&self, state: RequestState) -> Option<ChangeRequest> {
        match &self.op {
            VersionOp::ChangeRequest {
                name,
                bundle,
                rules,
                based_on,
            } => Some(ChangeRequest {
                hash: self.hash,
                author: self.author,
                timestamp: self.timestamp,
                name: name.clone(),
                bundle: *bundle,
                rules: *rules,
                based_on: *based_on,
                state,
            }),
            _ => None,
        }
    }
}

const COLUMNS: &str = "hash, author, seq, timestamp, status, kind, bundle, rules, refers_to, name";

#[derive(thiserror::Error, Debug)]
#[error("a row of the versions topic is not as this database writes them")]
struct NotAVersionOp;

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let op = match (kind.as_str(), hex_column_if_written(row, 8)?) {
        (VERSION_OP_TYPE, accepts) => VersionOp::Version {
            name: row.get(9)?,
            bundle: hex_column(row, 6)?,
            rules: hex_column(row, 7)?,
            accepts,
        },
        (CHANGE_REQUEST_OP_TYPE, Some(based_on)) => VersionOp::ChangeRequest {
            name: row.get(9)?,
            bundle: hex_column(row, 6)?,
            rules: hex_column(row, 7)?,
            based_on,
        },
        (DECLINE_OP_TYPE, Some(declines)) => VersionOp::Decline { declines },
        _ => return Err(not_as_written(5, NotAVersionOp)),
    };
    Ok(Stored {
        received: ReceivedVersionOp {
            hash: hex_column(row, 0)?,
            author: hex_column(row, 1)?,
            seq: row.get(2)?,
            timestamp: row.get(3)?,
            op,
        },
        status: row.get(4)?,
    })
}

fn list(
    connection: &Connection,
    which: &str,
    params: &[&dyn rusqlite::ToSql],
) -> rusqlite::Result<Vec<Stored>> {
    let mut query =
        connection.prepare(&format!("SELECT {COLUMNS} FROM version_ops WHERE {which}"))?;
    let rows = query.query_map(params, stored)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn with_hash(connection: &Connection, hash: &OpHash) -> rusqlite::Result<Option<Stored>> {
    Ok(connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM version_ops WHERE hash = ?1"),
            [hash.to_string()],
            stored,
        )
        .optional()?)
}

fn valid_with_hash(connection: &Connection, hash: &OpHash) -> rusqlite::Result<Option<Stored>> {
    Ok(with_hash(connection, hash)?.filter(|stored| stored.status == Status::Valid))
}

/// The operations at this place in the author's log, in the order they
/// arrived: more than one where the author forked it.
fn at_place_in_log(
    connection: &Connection,
    author: &Author,
    seq: u64,
) -> rusqlite::Result<Vec<(OpHash, Status)>> {
    let mut query = connection.prepare_cached(
        "SELECT hash, status FROM version_ops WHERE author = ?1 AND seq = ?2 ORDER BY position",
    )?;
    let rows = query.query_map(params![author.to_string(), seq], |row| {
        Ok((hex_column(row, 0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
fn published(connection: &Connection, genesis: &Genesis) -> rusqlite::Result<Vec<Version>> {
    let versions = list(
        connection,
        "author = ?1 AND status = ?2 AND kind = ?3 ORDER BY seq",
        params![genesis.author.to_string(), Status::Valid, VERSION_OP_TYPE],
    )?;
    Ok(versions
        .into_iter()
        .filter_map(|stored| stored.received.version())
        .collect())
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here, but for the rules of no
/// files, under which nothing is written.
pub(crate) fn rules_in_order(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<Vec<RulesHash>> {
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
pub(crate) fn can_write(connection: &Connection, tool: &Tool) -> rusqlite::Result<bool> {
    Ok(rules_in_order(connection, tool.genesis())?.contains(&tool.rules_hash()))
}

/// The author's answer to each change request they answered.
fn answers(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<HashMap<OpHash, RequestState>> {
    let answered = list(
        connection,
        "author = ?1 AND status = ?2 AND refers_to IS NOT NULL",
        params![genesis.author.to_string(), Status::Valid],
    )?;
    Ok(answered
        .into_iter()
        .filter_map(|stored| match stored.received.op {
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
    hash: &OpHash,
) -> rusqlite::Result<bool> {
    let is_a_request = valid_with_hash(connection, hash)?
        .is_some_and(|stored| matches!(stored.received.op, VersionOp::ChangeRequest { .. }));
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
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let by_the_author = *author == genesis.author;
    if let Some(name) = op.name()
        && tool_name(name).as_deref() != Some(name)
    {
        return Ok(Err(VersionRejection::NotAName));
    }
    match op {
        VersionOp::ChangeRequest { based_on, .. } => {
            if by_the_author {
                return Ok(Err(VersionRejection::AuthorAsks));
            }
            let on_a_version = valid_with_hash(connection, based_on)?.is_some_and(|stored| {
                stored.received.author == genesis.author
                    && matches!(stored.received.op, VersionOp::Version { .. })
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
            // Nothing is written under the rules of no files, so where they
            // come in the tool's past says nothing.
            let came_back = in_order.last() != Some(rules) && in_order.contains(rules);
            if came_back && *rules != RulesHash::of_no_files() {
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

/// Validates the operations of the versions topic, by the app's own rules.
struct ByTheAppsRules<'a> {
    genesis: &'a Genesis,
}

impl HeldOps for ByTheAppsRules<'_> {
    type Op = ReceivedVersionOp;

    fn validate_if_not_held(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<(ReceivedVersionOp, Status)>, StoreError> {
        let Some(Stored { received, status }) = with_hash(connection, hash)? else {
            return Ok(None);
        };
        if status.is_final() {
            return Ok(None);
        }
        // Two operations the author signed at one place in their log are
        // both refused, with all after them: otherwise which one counts
        // would depend on which a device got first.
        let forked = at_place_in_log(connection, &received.author, received.seq)?.len() > 1;
        let mut builds_on = Vec::new();
        if let Some(previous) = received.seq.checked_sub(1) {
            let previous = at_place_in_log(connection, &received.author, previous)?;
            if previous.is_empty() {
                builds_on.push(None);
            }
            builds_on.extend(previous.into_iter().map(|(_, status)| Some(status)));
        }
        if let Some(referred) = received.op.refers_to() {
            builds_on.push(with_hash(connection, &referred)?.map(|stored| stored.status));
        }
        let status = match Verdict::by_what_it_builds_on(builds_on) {
            _ if forked => Status::Rejected,
            Verdict::Waiting => return Ok(None),
            Verdict::Rejected => Status::Rejected,
            Verdict::Ready => {
                match validate(connection, self.genesis, &received.author, &received.op)? {
                    Ok(()) => Status::Valid,
                    Err(_) => Status::Rejected,
                }
            }
        };
        connection.execute(
            "UPDATE version_ops SET status = ?1 WHERE hash = ?2",
            params![status, received.hash.to_string()],
        )?;
        Ok(Some((received, status)))
    }

    /// The next in its author's log, and whatever answers it or was made
    /// on it.
    fn building_on(
        &self,
        connection: &Connection,
        op: &ReceivedVersionOp,
    ) -> Result<Vec<OpHash>, StoreError> {
        let mut query = connection.prepare_cached(
            "SELECT hash, position FROM version_ops WHERE author = ?1 AND seq = ?2 + 1
             UNION
             SELECT hash, position FROM version_ops WHERE refers_to = ?3
             ORDER BY 2",
        )?;
        let hashes = query
            .query_map(
                params![op.author.to_string(), op.seq, op.hash.to_string()],
                |row| hex_column(row, 0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(hashes)
    }
}

/// Takes in an operation of the versions topic, whoever published it and in
/// whatever order it arrives, and validates everything that was waiting for
/// it. Gives those that became valid, in the order they did, each told as
/// `became_valid` says. An operation this device already has changes
/// nothing.
pub(crate) fn receive(
    connection: &Connection,
    genesis: &Genesis,
    received: &ReceivedVersionOp,
) -> Result<Vec<ReceivedVersionOp>, StoreError> {
    let op = &received.op;
    let (bundle, rules) = match op {
        VersionOp::Version { bundle, rules, .. }
        | VersionOp::ChangeRequest { bundle, rules, .. } => (Some(bundle), Some(rules)),
        VersionOp::Decline { .. } => (None, None),
    };
    let inserted = connection.execute(
        "INSERT OR IGNORE INTO version_ops
         (hash, author, seq, timestamp, status, kind, bundle, rules, refers_to, name)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            received.hash.to_string(),
            received.author.to_string(),
            received.seq,
            received.timestamp,
            Status::Received,
            op.op_type(),
            bundle.map(|bundle| bundle.to_string()),
            rules.map(|rules| rules.to_string()),
            op.refers_to().map(|referred| referred.to_string()),
            op.name(),
        ],
    )?;
    if inserted == 0 {
        return Ok(Vec::new());
    }
    // Another already at its place in the log, if the author forked it
    // there, is looked at again with it.
    let at_its_place = at_place_in_log(connection, &received.author, received.seq)?;
    let woken = at_its_place.into_iter().map(|(hash, _)| hash).collect();
    validate_woken(&ByTheAppsRules { genesis }, connection, woken)
}

pub(crate) fn became_valid(received: ReceivedVersionOp) -> StoreEvent {
    if let VersionOp::Decline { declines } = received.op {
        return StoreEvent::ChangeRequestDeclined { request: declines };
    }
    received
        .version()
        .map(StoreEvent::VersionPublished)
        .or_else(|| {
            received
                .change_request(RequestState::Waiting)
                .map(StoreEvent::ChangeRequested)
        })
        .expect("what is not a decline is a version or a change request")
}

impl VersionsStore {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Self {
        VersionsStore { tool, database }
    }

    /// Every version the author published that this device has, oldest first.
    pub fn published(&self) -> Result<Vec<Version>, StoreError> {
        Ok(published(
            &self.database.lock().connection,
            self.tool.genesis(),
        )?)
    }

    /// What the author's newest version has the tool called. Nothing until
    /// one has arrived.
    pub fn name(&self) -> Result<Option<String>, StoreError> {
        Ok(self.published()?.pop().map(|newest| newest.name))
    }

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        let database = self.database.lock();
        let answers = answers(&database.connection, self.tool.genesis())?;
        let requests = list(
            &database.connection,
            "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
            params![Status::Valid, CHANGE_REQUEST_OP_TYPE],
        )?;
        Ok(requests
            .into_iter()
            .filter_map(|stored| {
                let state = answers
                    .get(&stored.received.hash)
                    .copied()
                    .unwrap_or_default();
                stored.received.change_request(state)
            })
            .collect())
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
    pub fn validate_draft(&self, author: &Author, draft: &VersionOp) -> Result<(), StoreError> {
        let database = self.database.lock();
        validate(&database.connection, self.tool.genesis(), author, draft)?
            .map_err(|rejection| StoreError::Rejected(Rejection::from(rejection)))
    }

    /// Where the author's next operation goes in their log of the versions
    /// topic.
    pub(crate) fn next_seq(&self, author: &Author) -> Result<u64, StoreError> {
        let next: u64 = self.database.lock().connection.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM version_ops WHERE author = ?1",
            [author.to_string()],
            |row| row.get(0),
        )?;
        Ok(next)
    }

    /// The bundles this device fetches and keeps: the one of the author's
    /// newest version, and a change request's only if this device is the
    /// tool's author or asked for it. An earlier version's is let go once a
    /// newer one arrives.
    pub fn bundles_wanted(&self, me: &Author) -> Result<Vec<WantedBundle>, StoreError> {
        let genesis = self.tool.genesis();
        let database = self.database.lock();
        let newest = published(&database.connection, genesis)?
            .pop()
            .map(|version| WantedBundle {
                bundle: version.bundle,
                author: genesis.author,
            });
        let requests = list(
            &database.connection,
            "status = ?1 AND kind = ?2 ORDER BY position",
            params![Status::Valid, CHANGE_REQUEST_OP_TYPE],
        )?;
        let requested = requests
            .into_iter()
            .map(|request| request.received)
            .filter(|request| *me == genesis.author || *me == request.author)
            .filter_map(|request| {
                Some(WantedBundle {
                    bundle: request.op.bundle()?,
                    author: request.author,
                })
            });
        Ok(newest.into_iter().chain(requested).collect())
    }

    /// Everyone with a valid operation in the versions topic.
    pub(crate) fn authors(&self) -> Result<Vec<Author>, StoreError> {
        let database = self.database.lock();
        let mut query = database.connection.prepare(
            "SELECT author FROM version_ops WHERE status = ?1
             GROUP BY author ORDER BY MIN(position)",
        )?;
        let authors = query
            .query_map([Status::Valid], |row| hex_column(row, 0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(authors)
    }
}

/// A bundle this device should hold, and who published the operation that
/// names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedBundle {
    pub bundle: BundleHash,
    pub author: Author,
}

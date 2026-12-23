use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use rusqlite::{Connection, OptionalExtension, Row, params};
use tool::{Author, BundleHash, Genesis, OpHash, RulesHash, Tool, VersionHash};

use super::{
    Branch, CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, ReceivedVersionOp,
    RequestState, SET_BRANCH_HEAD_OP_TYPE, VERSION_OP_TYPE, Version, VersionGraph, VersionOp,
    VersionRejection,
};
use crate::{
    Rejection, Status, StoreError, StoreEvent,
    database::{SharedDatabase, hex_column, not_as_written},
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
    -- version | set-branch-head | change-request | decline
    kind TEXT NOT NULL,
    -- The hash of the version it is, or of the one it names.
    version TEXT,
    -- Of a version, its parents as JSON.
    bundle TEXT,
    rules TEXT,
    parents TEXT,
    -- The change request a decline turns down.
    declines TEXT
);
-- Not unique: an author who signs two operations at one place in their log
-- forks it, and both are kept to be refused.
CREATE INDEX IF NOT EXISTS version_ops_in_log ON version_ops (author, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_kind ON version_ops (author, kind, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_version ON version_ops (version, kind);
CREATE INDEX IF NOT EXISTS version_ops_by_what_they_decline ON version_ops (declines);
-- The versions each operation names, for whoever waits for one.
CREATE TABLE IF NOT EXISTS versions_named (
    version TEXT NOT NULL,
    op TEXT NOT NULL,
    PRIMARY KEY (version, op)
) WITHOUT ROWID;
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

const COLUMNS: &str =
    "hash, author, seq, timestamp, status, kind, version, bundle, rules, parents, declines";

#[derive(thiserror::Error, Debug)]
#[error("a row of the versions topic is not as this database writes them")]
struct NotAVersionOp;

/// The version whose bundle, rules and parents are in the columns from
/// `first` on.
fn version(row: &Row<'_>, first: usize) -> rusqlite::Result<Version> {
    let parents: String = row.get(first + 2)?;
    Ok(Version {
        bundle: hex_column(row, first)?,
        rules: hex_column(row, first + 1)?,
        parents: serde_json::from_str(&parents)
            .map_err(|error| not_as_written(first + 2, error))?,
    })
}

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let op = match kind.as_str() {
        VERSION_OP_TYPE => VersionOp::Version(version(row, 7)?),
        SET_BRANCH_HEAD_OP_TYPE => VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: hex_column(row, 6)?,
        },
        CHANGE_REQUEST_OP_TYPE => VersionOp::ChangeRequest {
            version: hex_column(row, 6)?,
        },
        DECLINE_OP_TYPE => VersionOp::Decline {
            change_request: hex_column(row, 10)?,
        },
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

/// Every version the author published that this device has, oldest first:
/// each one the head of `main` has been at. One author's log has one order,
/// so there is always one newest version.
fn published(connection: &Connection, genesis: &Genesis) -> rusqlite::Result<Vec<Version>> {
    // The same version may be there more than once, published by different
    // people: it says the same.
    let mut query = connection.prepare_cached(
        "SELECT version.bundle, version.rules, version.parents
         FROM version_ops AS head JOIN version_ops AS version
         ON version.version = head.version AND version.kind = ?4 AND version.status = ?2
         WHERE head.author = ?1 AND head.status = ?2 AND head.kind = ?3
         GROUP BY head.seq ORDER BY head.seq",
    )?;
    let rows = query.query_map(
        params![
            genesis.author.to_string(),
            Status::Valid,
            SET_BRANCH_HEAD_OP_TYPE,
            VERSION_OP_TYPE
        ],
        |row| version(row, 0),
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every version there is here, of `main` or not.
fn graph(connection: &Connection) -> rusqlite::Result<VersionGraph> {
    let mut query = connection.prepare_cached(
        "SELECT bundle, rules, parents FROM version_ops WHERE kind = ?1 AND status = ?2",
    )?;
    let rows = query.query_map(params![VERSION_OP_TYPE, Status::Valid], |row| {
        version(row, 0)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn has_version(connection: &Connection, hash: &VersionHash) -> rusqlite::Result<bool> {
    let mut query = connection.prepare_cached(
        "SELECT 1 FROM version_ops WHERE version = ?1 AND kind = ?2 AND status = ?3",
    )?;
    Ok(query.exists(params![hash.to_string(), VERSION_OP_TYPE, Status::Valid])?)
}

/// Whether what it builds on besides its author's log is here: the versions
/// it names and, for a change request, a `main` to take it in.
fn has_what_it_names(
    connection: &Connection,
    genesis: &Genesis,
    op: &VersionOp,
) -> rusqlite::Result<bool> {
    for version in op.names() {
        if !has_version(connection, version)? {
            return Ok(false);
        }
    }
    let to_main = matches!(op, VersionOp::ChangeRequest { .. });
    Ok(!to_main || !published(connection, genesis)?.is_empty())
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here, but for the rules of no
/// files, under which nothing is written.
pub(crate) fn rules_in_order(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<Vec<RulesHash>> {
    Ok(in_order(&published(connection, genesis)?))
}

fn in_order(published: &[Version]) -> Vec<RulesHash> {
    let mut rules: Vec<RulesHash> = published.iter().map(|version| version.rules).collect();
    rules.dedup();
    rules
}

/// Whether this device can write: the author has published a version with
/// the rules of the bundle it runs, which is what it writes under.
pub(crate) fn can_write(connection: &Connection, tool: &Tool) -> rusqlite::Result<bool> {
    Ok(rules_in_order(connection, tool.genesis())?.contains(&tool.rules_hash()))
}

/// The change requests the author declined.
fn declined(connection: &Connection, genesis: &Genesis) -> rusqlite::Result<HashSet<OpHash>> {
    let declines = list(
        connection,
        "author = ?1 AND status = ?2 AND kind = ?3",
        params![genesis.author.to_string(), Status::Valid, DECLINE_OP_TYPE],
    )?;
    Ok(declines
        .into_iter()
        .filter_map(|stored| match stored.received.op {
            VersionOp::Decline { change_request } => Some(change_request),
            _ => None,
        })
        .collect())
}

/// The history of `main`: every version in it, with the first that the
/// author published it in, by its place among them.
struct MainHistory {
    /// Every version there is here, of `main` or not.
    graph: VersionGraph,
    published_in: HashMap<VersionHash, usize>,
}

impl MainHistory {
    fn read(connection: &Connection, genesis: &Genesis) -> rusqlite::Result<Self> {
        let graph = graph(connection)?;
        let mut published_in = HashMap::new();
        for (place, published) in published(connection, genesis)?.iter().enumerate() {
            let mut to_visit = vec![published.hash()];
            while let Some(hash) = to_visit.pop() {
                if published_in.contains_key(&hash) {
                    continue;
                }
                published_in.insert(hash, place);
                if let Some(version) = graph.get(&hash) {
                    to_visit.extend(&version.parents);
                }
            }
        }
        Ok(MainHistory {
            graph,
            published_in,
        })
    }

    fn contains(&self, version: &VersionHash) -> bool {
        self.published_in.contains_key(version)
    }

    /// Whether this version comes from the one the tool began with. That
    /// never changes, whatever `main` takes in later.
    fn comes_from_the_first(&self, version: VersionHash) -> bool {
        let is_the_first = |hash: &VersionHash| self.published_in.get(hash) == Some(&0);
        !is_the_first(&version) && self.graph.last_among(version, is_the_first).is_some()
    }

    /// The last version this one had in common with `main` before `main`
    /// took it in, if it did.
    fn base_of(&self, version: VersionHash) -> Option<&Version> {
        let taken_in = self.published_in.get(&version);
        self.graph.last_among(version, |hash| {
            self.published_in
                .get(hash)
                .is_some_and(|place| taken_in.is_none_or(|taken_in| place < taken_in))
        })
    }
}

/// The change requests that are `wanted`, each with what it changes and
/// as the author answered it, oldest first.
fn change_requests(
    connection: &Connection,
    genesis: &Genesis,
    wanted: impl Fn(&ReceivedVersionOp) -> bool,
) -> rusqlite::Result<Vec<ChangeRequest>> {
    let mut requests = list(
        connection,
        "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
        params![Status::Valid, CHANGE_REQUEST_OP_TYPE],
    )?;
    requests.retain(|stored| wanted(&stored.received));
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    let main = MainHistory::read(connection, genesis)?;
    let declined = declined(connection, genesis)?;
    Ok(requests
        .into_iter()
        .filter_map(|Stored { received, .. }| {
            let VersionOp::ChangeRequest { version } = received.op else {
                return None;
            };
            let state = if main.contains(&version) {
                RequestState::Accepted
            } else if declined.contains(&received.hash) {
                RequestState::Declined
            } else {
                RequestState::Waiting
            };
            Some(ChangeRequest {
                hash: received.hash,
                author: received.author,
                timestamp: received.timestamp,
                version: main.graph.get(&version)?.clone(),
                base: main.base_of(version)?.clone(),
                state,
            })
        })
        .collect())
}

/// The app's rules for the versions topic. The tool's genesis names its
/// author, who alone moves `main`, and the rules it began with, which the
/// first version must have: so a tool's network can only begin one way.
/// And rules never come back once replaced: each set has one place in the
/// tool's past, which is how the rules an operation names say when it was
/// written. `main` never leaves a version behind: each one it moves to comes
/// from the one it was at.
///
/// Anyone may publish a version made from others that are here, which is
/// nothing by itself. Only the author publishes one made from no other. The
/// tool begins with the first of those `main` is at, and what anyone asks
/// for must come from it: another the author never moved `main` to, as when
/// publishing stopped halfway, is left aside.
///
/// For a received operation, called once everything before it in its
/// author's log is valid, so the versions the author published are the ones
/// before it.
fn validate(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let by_the_author = *author == genesis.author;
    if !has_what_it_names(connection, genesis, op)? {
        return Ok(Err(VersionRejection::UnknownVersion));
    }
    match op {
        VersionOp::Version(version) => {
            if !version.parents.is_empty() {
                return Ok(Ok(()));
            }
            if !by_the_author {
                return Ok(Err(VersionRejection::NotABeginning));
            }
            if version.rules != genesis.rules {
                return Ok(Err(VersionRejection::NotTheGenesisRules));
            }
        }
        VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
        } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            let graph = graph(connection)?;
            let Some(head) = graph.get(version) else {
                return Ok(Err(VersionRejection::UnknownVersion));
            };
            let published = published(connection, genesis)?;
            let Some(before) = published.last().map(Version::hash) else {
                return Ok(if head.parents.is_empty() {
                    Ok(())
                } else {
                    Err(VersionRejection::NotABeginning)
                });
            };
            if before == *version || !graph.history(*version).contains(&before) {
                return Ok(Err(VersionRejection::LeavesMain));
            }
            // Nothing is written under the rules of no files, so where they
            // come in the tool's past says nothing.
            let in_order = in_order(&published);
            let came_back = in_order.last() != Some(&head.rules) && in_order.contains(&head.rules);
            if came_back && head.rules != RulesHash::of_no_files() {
                return Ok(Err(VersionRejection::RulesCameBack));
            }
        }
        VersionOp::ChangeRequest { version } => {
            if by_the_author {
                return Ok(Err(VersionRejection::AuthorAsks));
            }
            let main = MainHistory::read(connection, genesis)?;
            if !main.comes_from_the_first(*version) {
                return Ok(Err(VersionRejection::NotFromMain));
            }
        }
        VersionOp::Decline { change_request } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            let answered = change_requests(connection, genesis, |one| one.hash == *change_request)?;
            if !matches!(&answered[..], [one] if one.state == RequestState::Waiting) {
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
        if let VersionOp::Decline { change_request } = &received.op {
            builds_on.push(with_hash(connection, change_request)?.map(|stored| stored.status));
        }
        if !has_what_it_names(connection, self.genesis, &received.op)? {
            builds_on.push(None);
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

    /// The next in its author's log, whatever declines it, whatever names
    /// the version it is and, once there is a `main`, the change requests
    /// that waited for one.
    fn building_on(
        &self,
        connection: &Connection,
        op: &ReceivedVersionOp,
    ) -> Result<Vec<OpHash>, StoreError> {
        let mut query = connection.prepare_cached(
            "SELECT hash, position FROM version_ops WHERE author = ?1 AND seq = ?2 + 1
             UNION
             SELECT hash, position FROM version_ops WHERE declines = ?3
             UNION
             SELECT hash, position FROM version_ops
             WHERE hash IN (SELECT op FROM versions_named WHERE version = ?4)
             UNION
             SELECT hash, position FROM version_ops WHERE ?5 AND status = ?6 AND kind = ?7
             ORDER BY 2",
        )?;
        let version = match &op.op {
            VersionOp::Version(version) => Some(version.hash().to_string()),
            _ => None,
        };
        let begins_main = matches!(op.op, VersionOp::SetBranchHead { .. })
            && published(connection, self.genesis)?.len() == 1;
        let hashes = query
            .query_map(
                params![
                    op.author.to_string(),
                    op.seq,
                    op.hash.to_string(),
                    version,
                    begins_main,
                    Status::Received,
                    CHANGE_REQUEST_OP_TYPE,
                ],
                |row| hex_column(row, 0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(hashes)
    }
}

/// Takes in an operation of the versions topic, whoever published it and in
/// whatever order it arrives, and validates everything that was waiting for
/// it. Gives those that became valid, in the order they did, for `told` to
/// say. An operation this device already has changes nothing.
pub(crate) fn receive(
    connection: &Connection,
    genesis: &Genesis,
    received: &ReceivedVersionOp,
) -> Result<Vec<ReceivedVersionOp>, StoreError> {
    let op = &received.op;
    let (version, declines) = match op {
        VersionOp::Version(version) => (Some(version.hash()), None),
        VersionOp::SetBranchHead { version, .. } | VersionOp::ChangeRequest { version } => {
            (Some(*version), None)
        }
        VersionOp::Decline { change_request } => (None, Some(change_request)),
    };
    let made = match op {
        VersionOp::Version(version) => Some(version),
        _ => None,
    };
    let inserted = connection.execute(
        "INSERT OR IGNORE INTO version_ops
         (hash, author, seq, timestamp, status, kind, version, bundle, rules, parents,
          declines)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            received.hash.to_string(),
            received.author.to_string(),
            received.seq,
            received.timestamp,
            Status::Received,
            op.op_type(),
            version.map(|hash| hash.to_string()),
            made.map(|version| version.bundle.to_string()),
            made.map(|version| version.rules.to_string()),
            made.map(|version| serde_json::json!(version.parents).to_string()),
            declines.map(|hash| hash.to_string()),
        ],
    )?;
    if inserted == 0 {
        return Ok(Vec::new());
    }
    for named in op.names() {
        connection.execute(
            "INSERT OR IGNORE INTO versions_named (version, op) VALUES (?1, ?2)",
            [named.to_string(), received.hash.to_string()],
        )?;
    }
    // Another already at its place in the log, if the author forked it
    // there, is looked at again with it.
    let at_its_place = at_place_in_log(connection, &received.author, received.seq)?;
    let woken = at_its_place.into_iter().map(|(hash, _)| hash).collect();
    validate_woken(&ByTheAppsRules { genesis }, connection, woken)
}

/// What there is to tell of the operations that became valid, in the order
/// they did. A version is nothing to tell of until something names it.
pub(crate) fn told(
    connection: &Connection,
    genesis: &Genesis,
    became_valid: Vec<ReceivedVersionOp>,
) -> Result<Vec<StoreEvent>, StoreError> {
    let mut told = Vec::new();
    for received in became_valid {
        match received.op {
            VersionOp::Version(_) => {}
            VersionOp::SetBranchHead { version, .. } => {
                let published = published(connection, genesis)?;
                let version = published.into_iter().find(|one| one.hash() == version);
                told.extend(version.map(StoreEvent::VersionPublished));
            }
            VersionOp::ChangeRequest { .. } => {
                let request =
                    change_requests(connection, genesis, |one| one.hash == received.hash)?;
                told.extend(request.into_iter().map(StoreEvent::ChangeRequested));
            }
            VersionOp::Decline { change_request } => {
                told.push(StoreEvent::ChangeRequestDeclined {
                    request: change_request,
                });
            }
        }
    }
    Ok(told)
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

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        Ok(change_requests(
            &self.database.lock().connection,
            self.tool.genesis(),
            |_| true,
        )?)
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
    /// newest version and, if this device is the tool's author or asked for
    /// it, each change request's. While that waits, also the one it was made
    /// from, for the author to compare it with: whoever asks has it, and the
    /// author may have let it go, as any version's once a newer one
    /// arrives. Those of the versions in between stay where they were made.
    pub fn bundles_wanted(&self, me: &Author) -> Result<Vec<WantedBundle>, StoreError> {
        let genesis = self.tool.genesis();
        let database = self.database.lock();
        let mut wanted = Vec::new();
        if let Some(newest) = published(&database.connection, genesis)?.pop() {
            wanted.push(WantedBundle {
                bundle: newest.bundle,
                author: genesis.author,
            });
        }
        let is_my_business =
            |asked: &ReceivedVersionOp| *me == genesis.author || *me == asked.author;
        for request in change_requests(&database.connection, genesis, is_my_business)? {
            let from_whoever_asks = |bundle| WantedBundle {
                bundle,
                author: request.author,
            };
            wanted.push(from_whoever_asks(request.version.bundle));
            if request.state == RequestState::Waiting {
                wanted.push(from_whoever_asks(request.base.bundle));
            }
        }
        Ok(wanted)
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

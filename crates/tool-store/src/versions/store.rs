use std::{collections::HashSet, sync::Arc};

use rusqlite::{Connection, OptionalExtension, Row, params};
use tool::{Author, BundleHash, Genesis, OpHash, RulesHash, Tool, VersionHash};

use super::{
    CHANGE_REQUEST_OP_TYPE, Carried, ChangeRequest, DECLINE_OP_TYPE, ReceivedVersionOp,
    RequestState, VERSION_OP_TYPE, Version, VersionGraph, VersionOp, VersionRejection,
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
    -- version | change-request | decline
    kind TEXT NOT NULL,
    -- As JSON, the versions a version or a change request carries, the one
    -- it leads to last.
    carried TEXT,
    -- The change request a decline turns down.
    declines TEXT
);
-- Not unique: an author who signs two operations at one place in their log
-- forks it, and both are kept to be refused.
CREATE INDEX IF NOT EXISTS version_ops_in_log ON version_ops (author, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_what_they_decline ON version_ops (declines);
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

const COLUMNS: &str = "hash, author, seq, timestamp, status, kind, carried, declines";

#[derive(thiserror::Error, Debug)]
#[error("a row of the versions topic is not as this database writes them")]
struct NotAVersionOp;

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let carried = || -> rusqlite::Result<Carried> {
        serde_json::from_str(&row.get::<_, String>(6)?).map_err(|error| not_as_written(6, error))
    };
    let op = match kind.as_str() {
        VERSION_OP_TYPE => VersionOp::Version(carried()?),
        CHANGE_REQUEST_OP_TYPE => VersionOp::ChangeRequest(carried()?),
        DECLINE_OP_TYPE => VersionOp::Decline {
            declines: hex_column(row, 7)?,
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

/// The author's branch, as far as this device has it.
#[derive(Default)]
struct Main {
    /// Each version the author published, oldest first. One author's log has
    /// one order, so there is always one newest version.
    published: Vec<Version>,
    /// All of its versions: those, and the ones they come from.
    graph: VersionGraph,
}

impl Main {
    fn read(connection: &Connection, genesis: &Genesis) -> rusqlite::Result<Self> {
        let moves = list(
            connection,
            "author = ?1 AND status = ?2 AND kind = ?3 ORDER BY seq",
            params![genesis.author.to_string(), Status::Valid, VERSION_OP_TYPE],
        )?;
        let mut main = Main::default();
        for stored in moves {
            if let VersionOp::Version(carried) = stored.received.op {
                main.published.push(carried.head().clone());
                main.graph.extend(Vec::from(carried));
            }
        }
        Ok(main)
    }

    fn head(&self) -> Option<&Version> {
        self.published.last()
    }

    /// Where what an operation carries leaves `main`: the versions of it
    /// that the carried ones come from. What it carries counts before what
    /// `main` has, so the answer is the same whether or not `main` has taken
    /// them in since.
    fn left_at(&self, carried: &Carried) -> Result<HashSet<VersionHash>, NotFromMain> {
        let theirs: VersionGraph = carried.iter().cloned().collect();
        let head = carried.head().hash();
        let reached = theirs.history(head);
        if !carried.iter().all(|one| reached.contains(&one.hash())) {
            return Err(NotFromMain::Refused(VersionRejection::CarriesOthers));
        }
        let mut left_at = HashSet::new();
        for version in carried.iter() {
            if version.parents.is_empty() {
                return Err(NotFromMain::Refused(VersionRejection::NotABeginning));
            }
            for parent in &version.parents {
                if theirs.contains(parent) {
                    continue;
                }
                if !self.graph.contains(parent) {
                    return Err(NotFromMain::NotYet);
                }
                left_at.insert(*parent);
            }
        }
        Ok(left_at)
    }

    /// The last version `carried` had in common with `main` before `main`
    /// took it in, if it did.
    fn base_of(&self, carried: &Carried) -> Option<Version> {
        let head = carried.head().hash();
        let mut graph = self.graph.clone();
        graph.extend(carried.iter().cloned());
        let before = self
            .published
            .iter()
            .take_while(|published| !graph.history(published.hash()).contains(&head))
            .last()?;
        graph.last_in_common(head, before.hash()).cloned()
    }
}

/// Why what an operation carries does not come from `main`.
enum NotFromMain {
    /// It comes from something `main` doesn't have here, and may yet.
    NotYet,
    Refused(VersionRejection),
}

impl From<NotFromMain> for VersionRejection {
    fn from(not: NotFromMain) -> Self {
        match not {
            NotFromMain::NotYet => VersionRejection::NotFromMain,
            NotFromMain::Refused(rejection) => rejection,
        }
    }
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here, but for the rules of no
/// files, under which nothing is written.
pub(crate) fn rules_in_order(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<Vec<RulesHash>> {
    let mut rules: Vec<RulesHash> = Vec::new();
    for version in Main::read(connection, genesis)?.published {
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
            VersionOp::Decline { declines } => Some(declines),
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
    let Some(Stored { received, .. }) = valid_with_hash(connection, hash)? else {
        return Ok(false);
    };
    let VersionOp::ChangeRequest(carried) = received.op else {
        return Ok(false);
    };
    let taken_in = Main::read(connection, genesis)?
        .graph
        .contains(&carried.head().hash());
    Ok(!taken_in && !declined(connection, genesis)?.contains(hash))
}

/// These change requests, each with what it changes and as the author
/// answered it.
fn change_requests(
    connection: &Connection,
    genesis: &Genesis,
    requests: impl IntoIterator<Item = ReceivedVersionOp>,
) -> rusqlite::Result<Vec<ChangeRequest>> {
    let main = Main::read(connection, genesis)?;
    let declined = declined(connection, genesis)?;
    Ok(requests
        .into_iter()
        .filter_map(|request| {
            let VersionOp::ChangeRequest(carried) = request.op else {
                return None;
            };
            let state = if main.graph.contains(&carried.head().hash()) {
                RequestState::Accepted
            } else if declined.contains(&request.hash) {
                RequestState::Declined
            } else {
                RequestState::Waiting
            };
            Some(ChangeRequest {
                hash: request.hash,
                author: request.author,
                timestamp: request.timestamp,
                base: main.base_of(&carried)?,
                carried,
                state,
            })
        })
        .collect())
}

/// The app's rules for the versions topic. The tool's genesis names its
/// author, who alone publishes versions, and the rules it began with, which
/// the first version must have: so a tool's network can only begin one way.
/// And rules never come back once replaced: each set has one place in the
/// tool's past, which is how the rules an operation names say when it was
/// written. `main` never leaves a version behind: each one the author
/// publishes comes from the one before it. Anyone else may only ask for
/// changes, on a version of `main` this device has. For a received operation, called once everything before it
/// in its author's log is valid, so the versions this device has are the
/// ones before it.
fn validate(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let by_the_author = *author == genesis.author;
    match op {
        VersionOp::ChangeRequest(carried) => {
            if by_the_author {
                return Ok(Err(VersionRejection::AuthorAsks));
            }
            if let Err(not) = Main::read(connection, genesis)?.left_at(carried) {
                return Ok(Err(not.into()));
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
        VersionOp::Version(carried) => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            let rules = &carried.head().rules;
            let main = Main::read(connection, genesis)?;
            let Some(head) = main.head() else {
                if *rules != genesis.rules {
                    return Ok(Err(VersionRejection::NotTheGenesisRules));
                }
                if carried.iter().count() > 1 || !carried.head().parents.is_empty() {
                    return Ok(Err(VersionRejection::NotABeginning));
                }
                return Ok(Ok(()));
            };
            match main.left_at(carried) {
                Ok(left_at) if left_at.contains(&head.hash()) => {}
                Ok(_) => return Ok(Err(VersionRejection::LeavesMain)),
                Err(not) => return Ok(Err(not.into())),
            }
            let in_order = rules_in_order(connection, genesis)?;
            // Nothing is written under the rules of no files, so where they
            // come in the tool's past says nothing.
            let came_back = in_order.last() != Some(rules) && in_order.contains(rules);
            if came_back && *rules != RulesHash::of_no_files() {
                return Ok(Err(VersionRejection::RulesCameBack));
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
        match &received.op {
            VersionOp::Decline { declines } => {
                builds_on.push(with_hash(connection, declines)?.map(|stored| stored.status));
            }
            VersionOp::ChangeRequest(carried) => {
                let main = Main::read(connection, self.genesis)?;
                if let Err(NotFromMain::NotYet) = main.left_at(carried) {
                    builds_on.push(None);
                }
            }
            // The author's log says before it all that it comes from.
            VersionOp::Version(_) => {}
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

    /// The next in its author's log, whatever declines it and, as `main`
    /// moves, the change requests that waited for it to.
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
             SELECT hash, position FROM version_ops WHERE ?4 AND status = ?5 AND kind = ?6
             ORDER BY 2",
        )?;
        let hashes = query
            .query_map(
                params![
                    op.author.to_string(),
                    op.seq,
                    op.hash.to_string(),
                    matches!(op.op, VersionOp::Version(_)),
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
/// it. Gives those that became valid, in the order they did, each for `told`
/// to say. An operation this device already has changes
/// nothing.
pub(crate) fn receive(
    connection: &Connection,
    genesis: &Genesis,
    received: &ReceivedVersionOp,
) -> Result<Vec<ReceivedVersionOp>, StoreError> {
    let op = &received.op;
    let carried = op
        .carried()
        .map(|carried| serde_json::to_string(carried).expect("versions are plain JSON"));
    let declines = match op {
        VersionOp::Decline { declines } => Some(declines.to_string()),
        _ => None,
    };
    let inserted = connection.execute(
        "INSERT OR IGNORE INTO version_ops
         (hash, author, seq, timestamp, status, kind, carried, declines)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            received.hash.to_string(),
            received.author.to_string(),
            received.seq,
            received.timestamp,
            Status::Received,
            op.op_type(),
            carried,
            declines,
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

/// What there is to tell of the operations that became valid, in the order
/// they did.
pub(crate) fn told(
    connection: &Connection,
    genesis: &Genesis,
    became_valid: Vec<ReceivedVersionOp>,
) -> Result<Vec<StoreEvent>, StoreError> {
    let mut told = Vec::new();
    for received in became_valid {
        match &received.op {
            VersionOp::Version(carried) => {
                told.push(StoreEvent::VersionPublished(carried.head().clone()));
            }
            VersionOp::ChangeRequest(_) => {
                let request = change_requests(connection, genesis, [received])?;
                told.extend(request.into_iter().map(StoreEvent::ChangeRequested));
            }
            VersionOp::Decline { declines } => {
                told.push(StoreEvent::ChangeRequestDeclined { request: *declines });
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
        Ok(Main::read(&self.database.lock().connection, self.tool.genesis())?.published)
    }

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        let database = self.database.lock();
        let requests = list(
            &database.connection,
            "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
            params![Status::Valid, CHANGE_REQUEST_OP_TYPE],
        )?;
        let requests = requests.into_iter().map(|stored| stored.received);
        Ok(change_requests(
            &database.connection,
            self.tool.genesis(),
            requests,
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
    /// newest version, and a change request's only if this device is the
    /// tool's author or asked for it. An earlier version's is let go once a
    /// newer one arrives.
    pub fn bundles_wanted(&self, me: &Author) -> Result<Vec<WantedBundle>, StoreError> {
        let genesis = self.tool.genesis();
        let database = self.database.lock();
        let newest = Main::read(&database.connection, genesis)?
            .published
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

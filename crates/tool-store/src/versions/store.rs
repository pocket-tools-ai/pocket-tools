use std::{collections::HashSet, sync::Arc};

use rusqlite::{Connection, OptionalExtension, Row, params};
use tool::{Author, BundleHash, Genesis, OpHash, RulesHash, Tool, VersionHash};

use super::{
    Branch, BranchHistory, CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE,
    MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, ReceivedVersionOp, RequestState, SET_BRANCH_HEAD_OP_TYPE,
    VERSION_OP_TYPE, Version, VersionGraph, VersionOp, VersionRejection, WITHDRAW_OP_TYPE,
};
use crate::{
    Status, StoreError, StoreEvent, WriteRejection,
    database::{SharedDatabase, corrupt_column_error, hex_column},
    validation_order::{TopicValidator, Verdict, validate_with_dependents},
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
    -- The change request a decline turns down, or a withdrawal takes back.
    change_request TEXT,
    -- Of a change request, what whoever asks names it and says it does.
    title TEXT,
    summary TEXT
);
-- Not unique: an author who signs two operations at one place in their log
-- forks it, and both are kept to be refused.
CREATE INDEX IF NOT EXISTS version_ops_in_log ON version_ops (author, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_kind ON version_ops (author, kind, seq);
CREATE INDEX IF NOT EXISTS version_ops_by_version ON version_ops (version, kind);
CREATE INDEX IF NOT EXISTS version_ops_by_change_request ON version_ops (change_request);
-- The versions each operation names, for whoever waits for one.
CREATE TABLE IF NOT EXISTS version_dependencies (
    version TEXT NOT NULL,
    op TEXT NOT NULL,
    PRIMARY KEY (version, op)
) WITHOUT ROWID;
";

#[derive(Clone)]
pub struct VersionsStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
}

struct Stored {
    received: ReceivedVersionOp,
    status: Status,
}

const COLUMNS: &str = "hash, author, seq, timestamp, status, kind, version, bundle, rules, parents, change_request, title, summary";

#[derive(thiserror::Error, Debug)]
#[error("a row of the versions topic is not as this database writes them")]
struct NotAVersionOp;

fn version_from_columns(row: &Row<'_>, first_column: usize) -> rusqlite::Result<Version> {
    let parents: String = row.get(first_column + 2)?;
    Ok(Version {
        bundle: hex_column(row, first_column)?,
        rules: hex_column(row, first_column + 1)?,
        parents: serde_json::from_str(&parents)
            .map_err(|error| corrupt_column_error(first_column + 2, error))?,
    })
}

fn stored_op_from_row(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let op = match kind.as_str() {
        VERSION_OP_TYPE => VersionOp::Version(version_from_columns(row, 7)?),
        SET_BRANCH_HEAD_OP_TYPE => VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: hex_column(row, 6)?,
        },
        CHANGE_REQUEST_OP_TYPE => VersionOp::ChangeRequest {
            version: hex_column(row, 6)?,
            title: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
            summary: row.get::<_, Option<String>>(12)?.unwrap_or_default(),
        },
        DECLINE_OP_TYPE => VersionOp::Decline {
            change_request: hex_column(row, 10)?,
        },
        WITHDRAW_OP_TYPE => VersionOp::Withdraw {
            change_request: hex_column(row, 10)?,
        },
        _ => return Err(corrupt_column_error(5, NotAVersionOp)),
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

fn select_ops(
    connection: &Connection,
    which: &str,
    params: &[&dyn rusqlite::ToSql],
) -> rusqlite::Result<Vec<Stored>> {
    let mut query =
        connection.prepare(&format!("SELECT {COLUMNS} FROM version_ops WHERE {which}"))?;
    let rows = query.query_map(params, stored_op_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn op_with_hash(connection: &Connection, hash: &OpHash) -> rusqlite::Result<Option<Stored>> {
    Ok(connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM version_ops WHERE hash = ?1"),
            [hash.to_string()],
            stored_op_from_row,
        )
        .optional()?)
}

/// More than one if the author forked their log.
fn ops_at_seq(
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

fn heads_of_main_oldest_first(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<Vec<Version>> {
    // Grouped, as several people may have published the same version.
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
        |row| version_from_columns(row, 0),
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn load_version_graph(connection: &Connection) -> rusqlite::Result<VersionGraph> {
    let mut query = connection.prepare_cached(
        "SELECT bundle, rules, parents FROM version_ops WHERE kind = ?1 AND status = ?2",
    )?;
    let rows = query.query_map(params![VERSION_OP_TYPE, Status::Valid], |row| {
        version_from_columns(row, 0)
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn has_valid_version(connection: &Connection, hash: &VersionHash) -> rusqlite::Result<bool> {
    let mut query = connection.prepare_cached(
        "SELECT 1 FROM version_ops WHERE version = ?1 AND kind = ?2 AND status = ?3",
    )?;
    Ok(query.exists(params![hash.to_string(), VERSION_OP_TYPE, Status::Valid])?)
}

fn versions_in_log_of(
    connection: &Connection,
    author: &Author,
) -> rusqlite::Result<HashSet<VersionHash>> {
    let mut query = connection.prepare_cached(
        "SELECT version FROM version_ops WHERE author = ?1 AND kind = ?2 AND status = ?3",
    )?;
    let rows = query.query_map(
        params![author.to_string(), VERSION_OP_TYPE, Status::Valid],
        |row| hex_column(row, 0),
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The tool's author waits for nobody else's log.
fn dependencies_have_arrived(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<bool> {
    if *author == genesis.author {
        return Ok(true);
    }
    for version in op.referenced_versions() {
        if !has_valid_version(connection, version)? {
            return Ok(false);
        }
    }
    let needs_main = matches!(op, VersionOp::ChangeRequest { .. });
    Ok(!needs_main || !heads_of_main_oldest_first(connection, genesis)?.is_empty())
}

/// Rules never come back once replaced, so each has one place here, except the
/// rules of no files, under which nothing is written.
pub(crate) fn published_rules_oldest_first(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<Vec<RulesHash>> {
    Ok(distinct_rules_in_order(&heads_of_main_oldest_first(
        connection, genesis,
    )?))
}

fn distinct_rules_in_order(published: &[Version]) -> Vec<RulesHash> {
    let mut rules: Vec<RulesHash> = published.iter().map(|version| version.rules).collect();
    rules.dedup();
    rules
}

/// This device writes under the rules of the bundle it runs, so a published
/// version must have them.
pub(crate) fn can_write(connection: &Connection, tool: &Tool) -> rusqlite::Result<bool> {
    Ok(published_rules_oldest_first(connection, tool.genesis())?.contains(&tool.rules_hash()))
}

fn declined_change_requests(
    connection: &Connection,
    genesis: &Genesis,
) -> rusqlite::Result<HashSet<OpHash>> {
    change_requests_named_by(
        connection,
        "author = ?1 AND status = ?2 AND kind = ?3",
        params![genesis.author.to_string(), Status::Valid, DECLINE_OP_TYPE],
    )
}

/// Each by whoever asked for it: validation lets nobody else.
fn withdrawn_change_requests(connection: &Connection) -> rusqlite::Result<HashSet<OpHash>> {
    change_requests_named_by(
        connection,
        "status = ?1 AND kind = ?2",
        params![Status::Valid, WITHDRAW_OP_TYPE],
    )
}

fn change_requests_named_by(
    connection: &Connection,
    which_ops: &str,
    params: &[&dyn rusqlite::ToSql],
) -> rusqlite::Result<HashSet<OpHash>> {
    let ops = select_ops(connection, which_ops, params)?;
    Ok(ops
        .into_iter()
        .filter_map(|stored| match stored.received.op {
            VersionOp::Decline { change_request } | VersionOp::Withdraw { change_request } => {
                Some(change_request)
            }
            _ => None,
        })
        .collect())
}

fn change_requests_oldest_first(
    connection: &Connection,
    genesis: &Genesis,
    filter: impl Fn(&ReceivedVersionOp) -> bool,
) -> rusqlite::Result<Vec<ChangeRequest>> {
    let mut requests = select_ops(
        connection,
        "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
        params![Status::Valid, CHANGE_REQUEST_OP_TYPE],
    )?;
    requests.retain(|stored| filter(&stored.received));
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    let graph = load_version_graph(connection)?;
    let main = BranchHistory::new(&graph, &heads_of_main_oldest_first(connection, genesis)?);
    let declined = declined_change_requests(connection, genesis)?;
    let withdrawn = withdrawn_change_requests(connection)?;
    Ok(requests
        .into_iter()
        .filter_map(|Stored { received, .. }| {
            let VersionOp::ChangeRequest {
                version,
                title,
                summary,
            } = received.op
            else {
                return None;
            };
            let state = if main.contains(&version) {
                RequestState::Accepted
            } else if declined.contains(&received.hash) {
                RequestState::Declined
            } else if withdrawn.contains(&received.hash) {
                RequestState::Withdrawn
            } else {
                RequestState::Waiting
            };
            Some(ChangeRequest {
                hash: received.hash,
                author: received.author,
                timestamp: received.timestamp,
                title,
                summary,
                version: graph.get(&version)?.clone(),
                merge_base: main.merge_base(version)?.clone(),
                state,
            })
        })
        .collect())
}

/// For a received operation, called only once all before it in its author's log
/// is valid.
fn validate(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let is_the_author = *author == genesis.author;
    if !dependencies_have_arrived(connection, genesis, author, op)? {
        return Ok(Err(VersionRejection::UnknownVersion));
    }
    if is_the_author && !are_in_log_of(connection, author, op.referenced_versions())? {
        return Ok(Err(VersionRejection::UnknownVersion));
    }
    match op {
        VersionOp::Version(version) => Ok(validate_version(genesis, is_the_author, version)),
        VersionOp::SetBranchHead { .. } if !is_the_author => {
            Ok(Err(VersionRejection::NotTheAuthor))
        }
        VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
        } => validate_new_head_of_main(connection, genesis, version),
        VersionOp::ChangeRequest { .. } if is_the_author => Ok(Err(VersionRejection::AuthorAsks)),
        VersionOp::ChangeRequest { title, .. } if title.chars().count() > MAX_TITLE_CHARS => {
            Ok(Err(VersionRejection::TitleTooLong))
        }
        VersionOp::ChangeRequest { summary, .. } if summary.chars().count() > MAX_SUMMARY_CHARS => {
            Ok(Err(VersionRejection::SummaryTooLong))
        }
        VersionOp::ChangeRequest { version, .. } => {
            validate_change_request(connection, genesis, version)
        }
        VersionOp::Decline { .. } if !is_the_author => Ok(Err(VersionRejection::NotTheAuthor)),
        VersionOp::Decline { change_request } => {
            validate_decline(connection, genesis, change_request)
        }
        VersionOp::Withdraw { change_request } => {
            validate_withdrawal(connection, genesis, author, change_request)
        }
    }
}

/// Otherwise whoever lacks someone else's log could not follow `main`.
fn are_in_log_of(
    connection: &Connection,
    author: &Author,
    versions: &[VersionHash],
) -> rusqlite::Result<bool> {
    if versions.is_empty() {
        return Ok(true);
    }
    let in_log = versions_in_log_of(connection, author)?;
    Ok(versions.iter().all(|version| in_log.contains(version)))
}

fn validate_version(
    genesis: &Genesis,
    is_the_author: bool,
    version: &Version,
) -> Result<(), VersionRejection> {
    match &version.parents[..] {
        [] if !is_the_author => Err(VersionRejection::RootNotByTheAuthor),
        [] if version.rules != genesis.rules => Err(VersionRejection::NotTheGenesisRules),
        [] | [_] => Ok(()),
        [one, other] if one != other => Ok(()),
        _ => Err(VersionRejection::TooManyParents),
    }
}

fn validate_new_head_of_main(
    connection: &Connection,
    genesis: &Genesis,
    new_head_hash: &VersionHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let graph = load_version_graph(connection)?;
    let Some(new_head) = graph.get(new_head_hash) else {
        return Ok(Err(VersionRejection::UnknownVersion));
    };
    let heads = heads_of_main_oldest_first(connection, genesis)?;
    let Some(current_head) = heads.last().map(Version::hash) else {
        return Ok(if new_head.parents.is_empty() {
            Ok(())
        } else {
            Err(VersionRejection::FirstVersionHasParents)
        });
    };
    let is_descendant = current_head != *new_head_hash
        && graph
            .self_and_ancestors(*new_head_hash)
            .contains(&current_head);
    if !is_descendant {
        return Ok(Err(VersionRejection::NotADescendantOfMain));
    }
    // Each set of rules has one place in the tool's past, so the rules an
    // operation names say when it was written. None names those of no files.
    let past_rules = distinct_rules_in_order(&heads);
    let rules_come_back =
        past_rules.last() != Some(&new_head.rules) && past_rules.contains(&new_head.rules);
    if rules_come_back && new_head.rules != RulesHash::of_no_files() {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    Ok(Ok(()))
}

/// Another root the author published does not count: publishing a new tool may
/// have stopped halfway and left one.
fn validate_change_request(
    connection: &Connection,
    genesis: &Genesis,
    version: &VersionHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let graph = load_version_graph(connection)?;
    let main = BranchHistory::new(&graph, &heads_of_main_oldest_first(connection, genesis)?);
    Ok(if main.first_head_is_ancestor_of(*version) {
        Ok(())
    } else {
        Err(VersionRejection::NotADescendantOfTheFirstVersion)
    })
}

fn validate_decline(
    connection: &Connection,
    genesis: &Genesis,
    change_request: &OpHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let declined = change_requests_oldest_first(connection, genesis, |request| {
        request.hash == *change_request
    })?;
    // Also one withdrawn: what the author may answer depends only on the
    // author's own log, so devices agree whichever arrives first.
    let is_waiting = declined.iter().any(|request| {
        matches!(
            request.state,
            RequestState::Waiting | RequestState::Withdrawn
        )
    });
    Ok(if is_waiting {
        Ok(())
    } else {
        Err(VersionRejection::AnswersNothing)
    })
}

/// Not whether it still waits: whoever asked may withdraw it as the author
/// accepts it, and the devices must agree whichever comes first. Accepted wins.
fn validate_withdrawal(
    connection: &Connection,
    genesis: &Genesis,
    by: &Author,
    change_request: &OpHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let requests = change_requests_oldest_first(connection, genesis, |request| {
        request.hash == *change_request
    })?;
    Ok(match requests.first() {
        Some(request) if request.author == *by => Ok(()),
        Some(_) => Err(VersionRejection::NotWhoAsked),
        None => Err(VersionRejection::AnswersNothing),
    })
}

struct VersionsTopicValidator<'a> {
    genesis: &'a Genesis,
}

impl TopicValidator for VersionsTopicValidator<'_> {
    type Op = ReceivedVersionOp;

    fn validate_if_ready(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<(ReceivedVersionOp, Status)>, StoreError> {
        let Some(Stored { received, status }) = op_with_hash(connection, hash)? else {
            return Ok(None);
        };
        if status.is_final() {
            return Ok(None);
        }
        // Both operations of a fork are refused: otherwise the one that counts
        // would depend on which a device got first.
        let forked = ops_at_seq(connection, &received.author, received.seq)?.len() > 1;
        let mut dependencies = Vec::new();
        if let Some(previous) = received.seq.checked_sub(1) {
            let previous = ops_at_seq(connection, &received.author, previous)?;
            if previous.is_empty() {
                dependencies.push(None);
            }
            dependencies.extend(previous.into_iter().map(|(_, status)| Some(status)));
        }
        if let VersionOp::Decline { change_request } = &received.op {
            dependencies
                .push(op_with_hash(connection, change_request)?.map(|stored| stored.status));
        }
        if !dependencies_have_arrived(connection, self.genesis, &received.author, &received.op)? {
            dependencies.push(None);
        }
        let status = match Verdict::from_dependencies(dependencies) {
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

    /// With the first head of `main`, also the change requests that waited for
    /// one.
    fn dependents_of(
        &self,
        connection: &Connection,
        op: &ReceivedVersionOp,
    ) -> Result<Vec<OpHash>, StoreError> {
        let mut query = connection.prepare_cached(
            "SELECT hash, position FROM version_ops WHERE author = ?1 AND seq = ?2 + 1
             UNION
             SELECT hash, position FROM version_ops WHERE change_request = ?3
             UNION
             SELECT hash, position FROM version_ops
             WHERE hash IN (SELECT op FROM version_dependencies WHERE version = ?4)
             UNION
             SELECT hash, position FROM version_ops WHERE ?5 AND status = ?6 AND kind = ?7
             ORDER BY 2",
        )?;
        let version = match &op.op {
            VersionOp::Version(version) => Some(version.hash().to_string()),
            _ => None,
        };
        let is_first_head = matches!(op.op, VersionOp::SetBranchHead { .. })
            && heads_of_main_oldest_first(connection, self.genesis)?.len() == 1;
        let hashes = query
            .query_map(
                params![
                    op.author.to_string(),
                    op.seq,
                    op.hash.to_string(),
                    version,
                    is_first_head,
                    Status::Received,
                    CHANGE_REQUEST_OP_TYPE,
                ],
                |row| hex_column(row, 0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(hashes)
    }
}

pub(crate) fn receive(
    connection: &Connection,
    genesis: &Genesis,
    received: &ReceivedVersionOp,
) -> Result<Vec<ReceivedVersionOp>, StoreError> {
    let op = &received.op;
    let (version, change_request) = match op {
        VersionOp::Version(version) => (Some(version.hash()), None),
        VersionOp::SetBranchHead { version, .. } | VersionOp::ChangeRequest { version, .. } => {
            (Some(*version), None)
        }
        VersionOp::Decline { change_request } | VersionOp::Withdraw { change_request } => {
            (None, Some(change_request))
        }
    };
    let version_record = match op {
        VersionOp::Version(version) => Some(version),
        _ => None,
    };
    let inserted = connection.execute(
        "INSERT OR IGNORE INTO version_ops
         (hash, author, seq, timestamp, status, kind, version, bundle, rules, parents,
          change_request, title, summary)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            received.hash.to_string(),
            received.author.to_string(),
            received.seq,
            received.timestamp,
            Status::Received,
            op.op_type(),
            version.map(|hash| hash.to_string()),
            version_record.map(|version| version.bundle.to_string()),
            version_record.map(|version| version.rules.to_string()),
            version_record.map(|version| serde_json::json!(version.parents).to_string()),
            change_request.map(|hash| hash.to_string()),
            match op {
                VersionOp::ChangeRequest { title, .. } => Some(title.as_str()),
                _ => None,
            },
            match op {
                VersionOp::ChangeRequest { summary, .. } => Some(summary.as_str()),
                _ => None,
            },
        ],
    )?;
    if inserted == 0 {
        return Ok(Vec::new());
    }
    for version in op.referenced_versions() {
        connection.execute(
            "INSERT OR IGNORE INTO version_dependencies (version, op) VALUES (?1, ?2)",
            [version.to_string(), received.hash.to_string()],
        )?;
    }
    let itself_and_its_forks = ops_at_seq(connection, &received.author, received.seq)?
        .into_iter()
        .map(|(hash, _)| hash)
        .collect();
    validate_with_dependents(
        &VersionsTopicValidator { genesis },
        connection,
        itself_and_its_forks,
    )
}

pub(crate) fn events_of_valid_version_ops(
    connection: &Connection,
    genesis: &Genesis,
    newly_valid_ops: Vec<ReceivedVersionOp>,
) -> Result<Vec<StoreEvent>, StoreError> {
    let mut events = Vec::new();
    for received in newly_valid_ops {
        match received.op {
            VersionOp::Version(_) => {}
            VersionOp::SetBranchHead { version, .. } => {
                let published = heads_of_main_oldest_first(connection, genesis)?;
                let version = published.into_iter().find(|one| one.hash() == version);
                events.extend(version.map(StoreEvent::VersionPublished));
            }
            VersionOp::ChangeRequest { .. } => {
                let request = change_requests_oldest_first(connection, genesis, |request| {
                    request.hash == received.hash
                })?;
                events.extend(request.into_iter().map(StoreEvent::ChangeRequested));
            }
            VersionOp::Decline { change_request } => {
                events.push(StoreEvent::ChangeRequestDeclined {
                    request: change_request,
                });
            }
            VersionOp::Withdraw { change_request } => {
                events.push(StoreEvent::ChangeRequestWithdrawn {
                    request: change_request,
                });
            }
        }
    }
    Ok(events)
}

impl VersionsStore {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Self {
        VersionsStore { tool, database }
    }

    pub fn published(&self) -> Result<Vec<Version>, StoreError> {
        Ok(heads_of_main_oldest_first(
            &self.database.lock().connection,
            self.tool.genesis(),
        )?)
    }

    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        Ok(change_requests_oldest_first(
            &self.database.lock().connection,
            self.tool.genesis(),
            |_| true,
        )?)
    }

    pub fn history_missing_from_log_of(
        &self,
        author: &Author,
        version: VersionHash,
    ) -> Result<Vec<Version>, StoreError> {
        let database = self.database.lock();
        let in_log = versions_in_log_of(&database.connection, author)?;
        let graph = load_version_graph(&database.connection)?;
        Ok(graph.missing_history_oldest_first(version, |hash| in_log.contains(hash)))
    }

    pub fn can_write(&self) -> Result<bool, StoreError> {
        Ok(can_write(&self.database.lock().connection, &self.tool)?)
    }

    pub fn validate_version_op_to_write(
        &self,
        author: &Author,
        draft: &VersionOp,
    ) -> Result<(), StoreError> {
        let database = self.database.lock();
        validate(&database.connection, self.tool.genesis(), author, draft)?
            .map_err(|rejection| StoreError::Rejected(WriteRejection::from(rejection)))
    }

    pub(crate) fn next_seq(&self, author: &Author) -> Result<u64, StoreError> {
        let next: u64 = self.database.lock().connection.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM version_ops WHERE author = ?1",
            [author.to_string()],
            |row| row.get(0),
        )?;
        Ok(next)
    }

    /// A waiting change request brings its merge base too: the author compares
    /// the two, and may no longer have it. Whoever asks does.
    pub fn list_needed_bundles(&self, me: &Author) -> Result<Vec<NeededBundle>, StoreError> {
        let genesis = self.tool.genesis();
        let database = self.database.lock();
        let mut wanted = Vec::new();
        if let Some(newest) = heads_of_main_oldest_first(&database.connection, genesis)?.pop() {
            wanted.push(NeededBundle {
                bundle: newest.bundle,
                author: genesis.author,
            });
        }
        let concerns_me =
            |request: &ReceivedVersionOp| *me == genesis.author || *me == request.author;
        for request in change_requests_oldest_first(&database.connection, genesis, concerns_me)? {
            let from_requester = |bundle| NeededBundle {
                bundle,
                author: request.author,
            };
            wanted.push(from_requester(request.version.bundle));
            if request.state == RequestState::Waiting {
                wanted.push(from_requester(request.merge_base.bundle));
            }
        }
        Ok(wanted)
    }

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeededBundle {
    pub bundle: BundleHash,
    pub author: Author,
}

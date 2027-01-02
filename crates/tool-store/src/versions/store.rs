use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::Path,
    sync::Arc,
};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;
use tool::{Author, BlobHash, BundleHash, Genesis, OpHash, RulesHash, Tool, VersionHash};

use super::{
    ASK_TO_BE_AUTHOR_OP_TYPE, AUTHOR_PROFILE_OP_TYPE, AuthorRequest, Branch, BranchHistory,
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_AUTHOR_OP_TYPE, DECLINE_OP_TYPE, MAX_NAME_CHARS,
    MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, MainHistory, Profile, PublishedVersion, ReceivedVersionOp,
    RequestState, SET_BRANCH_HEAD_OP_TYPE, START_AUTHORS_GROUP_OP_TYPE, VERSION_OP_TYPE, Version,
    VersionGraph, VersionOp, VersionRejection, WITHDRAW_OP_TYPE,
};
use crate::{
    Status, StoreError, StoreEvent, WriteRejection,
    database::{SharedDatabase, corrupt_column_error, hex_column, hex_column_if_written},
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
    -- As `VersionOp::op_type` names them.
    kind TEXT NOT NULL,
    -- The hash of the version it is, or of the one it names.
    version TEXT,
    -- Of a version, its parents as JSON.
    bundle TEXT,
    rules TEXT,
    parents TEXT,
    -- The request, to change the tool or to be its author, that this declines or
    -- takes back.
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
-- Empty until whoever made the tool lets someone else be its author.
CREATE TABLE IF NOT EXISTS tool_authors (author TEXT PRIMARY KEY) WITHOUT ROWID;
";

/// Of `version_ops`, since a tool can have several authors: a database from before
/// lacks them.
const COLUMNS_OF_AUTHORS: [(&str, &str); 6] = [
    ("is_by_an_author", "INTEGER NOT NULL DEFAULT 1"),
    // Of a new head of `main`, as JSON.
    ("takes_place_of", "TEXT"),
    ("seen_author_changes", "TEXT"),
    ("authors_group", "TEXT"),
    ("name", "TEXT"),
    ("avatar", "TEXT"),
];

pub(crate) fn add_missing_columns(connection: &Connection) -> rusqlite::Result<()> {
    for (column, definition) in COLUMNS_OF_AUTHORS {
        let is_there = connection
            .prepare("SELECT 1 FROM pragma_table_info('version_ops') WHERE name = ?1")?
            .exists([column])?;
        if !is_there {
            connection.execute_batch(&format!(
                "ALTER TABLE version_ops ADD COLUMN {column} {definition}"
            ))?;
        }
    }
    Ok(())
}

#[derive(Clone)]
pub struct VersionsStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
}

struct Stored {
    received: ReceivedVersionOp,
    status: Status,
}

const COLUMNS: &str = "hash, author, seq, timestamp, status, kind, version, bundle, rules, parents, change_request, title, summary, \
     is_by_an_author, takes_place_of, seen_author_changes, authors_group, name, avatar";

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

fn list_from_column<T: DeserializeOwned>(row: &Row<'_>, column: usize) -> rusqlite::Result<Vec<T>> {
    let Some(list) = row.get::<_, Option<String>>(column)? else {
        return Ok(Vec::new());
    };
    serde_json::from_str(&list).map_err(|error| corrupt_column_error(column, error))
}

fn stored_op_from_row(row: &Row<'_>) -> rusqlite::Result<Stored> {
    let kind: String = row.get(5)?;
    let text = |column| {
        Ok::<_, rusqlite::Error>(row.get::<_, Option<String>>(column)?.unwrap_or_default())
    };
    let profile = || {
        Ok::<_, rusqlite::Error>(Profile {
            name: text(17)?,
            avatar: hex_column_if_written(row, 18)?,
        })
    };
    let op = match kind.as_str() {
        VERSION_OP_TYPE => VersionOp::Version(version_from_columns(row, 7)?),
        SET_BRANCH_HEAD_OP_TYPE => VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: hex_column(row, 6)?,
            takes_place_of: list_from_column(row, 14)?,
            seen_author_changes: list_from_column(row, 15)?,
        },
        CHANGE_REQUEST_OP_TYPE => VersionOp::ChangeRequest {
            version: hex_column(row, 6)?,
            title: text(11)?,
            summary: text(12)?,
        },
        DECLINE_OP_TYPE => VersionOp::Decline {
            change_request: hex_column(row, 10)?,
            seen_author_changes: list_from_column(row, 15)?,
        },
        WITHDRAW_OP_TYPE => VersionOp::Withdraw {
            change_request: hex_column(row, 10)?,
        },
        START_AUTHORS_GROUP_OP_TYPE => VersionOp::StartAuthorsGroup {
            creation: hex_column(row, 16)?,
        },
        AUTHOR_PROFILE_OP_TYPE => VersionOp::AuthorProfile(profile()?),
        ASK_TO_BE_AUTHOR_OP_TYPE => VersionOp::AskToBeAuthor(profile()?),
        DECLINE_AUTHOR_OP_TYPE => VersionOp::DeclineAuthor {
            request: hex_column(row, 10)?,
            seen_author_changes: list_from_column(row, 15)?,
        },
        _ => return Err(corrupt_column_error(5, NotAVersionOp)),
    };
    Ok(Stored {
        received: ReceivedVersionOp {
            hash: hex_column(row, 0)?,
            author: hex_column(row, 1)?,
            seq: row.get(2)?,
            timestamp: row.get(3)?,
            is_by_an_author: row.get(13)?,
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

pub(crate) fn main_history(connection: &Connection) -> rusqlite::Result<MainHistory> {
    // Grouped, as several people may have published the same version.
    let mut query = connection.prepare_cached(
        "SELECT version.bundle, version.rules, version.parents, head.author, head.takes_place_of,
                head.position
         FROM version_ops AS head JOIN version_ops AS version
         ON version.version = head.version AND version.kind = ?3 AND version.status = ?1
         WHERE head.status = ?1 AND head.kind = ?2
         GROUP BY head.author, head.seq ORDER BY head.seq",
    )?;
    let rows = query.query_map(
        params![Status::Valid, SET_BRANCH_HEAD_OP_TYPE, VERSION_OP_TYPE],
        |row| {
            let published = PublishedVersion {
                version: version_from_columns(row, 0)?,
                published_by: hex_column(row, 3)?,
                takes_place_of: list_from_column(row, 4)?.into_iter().collect(),
            };
            Ok((row.get::<_, u64>(5)?, published))
        },
    )?;
    let mut last_by_author: HashMap<Author, VersionHash> = HashMap::new();
    let mut arrived = Vec::new();
    for published in rows {
        let (position, mut published) = published?;
        let their_last = last_by_author.insert(published.published_by, published.version.hash());
        published.takes_place_of.extend(their_last);
        arrived.push((position, published));
    }
    arrived.sort_by_key(|(position, _)| *position);
    let arrived = arrived.into_iter().map(|(_, published)| published);
    Ok(MainHistory::from_arrived(arrived.collect()))
}

fn last_published_by(
    connection: &Connection,
    author: &Author,
) -> rusqlite::Result<Option<VersionHash>> {
    Ok(connection
        .prepare_cached(
            "SELECT version FROM version_ops
             WHERE author = ?1 AND kind = ?2 AND status = ?3 ORDER BY seq DESC LIMIT 1",
        )?
        .query_row(
            params![author.to_string(), SET_BRANCH_HEAD_OP_TYPE, Status::Valid],
            |row| hex_column(row, 0),
        )
        .optional()?)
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

/// Whoever made the tool waits for nobody to begin it: anyone else only copies its
/// first version.
fn versions_to_wait_for(genesis: &Genesis, author: &Author, op: &VersionOp) -> Vec<VersionHash> {
    match op {
        VersionOp::Version(version) if version.parents.is_empty() && *author != genesis.author => {
            vec![version.hash()]
        }
        _ => op.referenced_versions().to_vec(),
    }
}

fn dependencies_have_arrived(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    op: &VersionOp,
) -> rusqlite::Result<bool> {
    for version in versions_to_wait_for(genesis, author, op) {
        if !has_valid_version(connection, &version)? {
            return Ok(false);
        }
    }
    match op {
        VersionOp::ChangeRequest { .. } => Ok(!main_history(connection)?.is_empty()),
        VersionOp::SetBranchHead { takes_place_of, .. } => {
            let main = main_history(connection)?;
            Ok(takes_place_of.iter().all(|version| main.contains(version)))
        }
        _ => Ok(true),
    }
}

/// This device writes under the rules of the bundle it runs, so a published
/// version must have them.
pub(crate) fn can_write(connection: &Connection, tool: &Tool) -> rusqlite::Result<bool> {
    Ok(main_history(connection)?
        .rules()
        .contains(&tool.rules_hash()))
}

/// Each declined by an author, or withdrawn by whoever asked for it: validation
/// lets nobody else.
fn requests_named_by(connection: &Connection, op_type: &str) -> rusqlite::Result<HashSet<OpHash>> {
    let mut query = connection
        .prepare_cached("SELECT change_request FROM version_ops WHERE status = ?1 AND kind = ?2")?;
    let named = query.query_map(params![Status::Valid, op_type], |row| hex_column(row, 0))?;
    Ok(named.collect::<Result<_, _>>()?)
}

fn change_requests_oldest_first(
    connection: &Connection,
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
    let main = BranchHistory::new(&graph, &main_history(connection)?.versions());
    let declined = requests_named_by(connection, DECLINE_OP_TYPE)?;
    let withdrawn = requests_named_by(connection, WITHDRAW_OP_TYPE)?;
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

fn author_requests_oldest_first(connection: &Connection) -> rusqlite::Result<Vec<AuthorRequest>> {
    let requests = select_ops(
        connection,
        "status = ?1 AND kind = ?2 ORDER BY timestamp, hash",
        params![Status::Valid, ASK_TO_BE_AUTHOR_OP_TYPE],
    )?;
    let declined = requests_named_by(connection, DECLINE_AUTHOR_OP_TYPE)?;
    let requests = requests.into_iter().filter_map(|Stored { received, .. }| {
        let VersionOp::AskToBeAuthor(profile) = received.op else {
            return None;
        };
        Some(AuthorRequest {
            hash: received.hash,
            author: received.author,
            timestamp: received.timestamp,
            profile,
            is_declined: declined.contains(&received.hash),
        })
    });
    Ok(requests.collect())
}

/// For a received operation, called only once all before it in its author's log
/// is valid.
fn validate(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    is_by_an_author: bool,
    op: &VersionOp,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    if !dependencies_have_arrived(connection, genesis, author, op)? {
        return Ok(Err(VersionRejection::UnknownVersion));
    }
    if op.seen_author_changes().is_some() && !is_by_an_author {
        return Ok(Err(VersionRejection::NotAnAuthor));
    }
    match op {
        VersionOp::Version(version) => Ok(validate_version(genesis, version)),
        VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
            takes_place_of,
            ..
        } => validate_new_head_of_main(connection, genesis, author, version, takes_place_of),
        VersionOp::ChangeRequest { title, .. } if title.chars().count() > MAX_TITLE_CHARS => {
            Ok(Err(VersionRejection::TitleTooLong))
        }
        VersionOp::ChangeRequest { summary, .. } if summary.chars().count() > MAX_SUMMARY_CHARS => {
            Ok(Err(VersionRejection::SummaryTooLong))
        }
        VersionOp::ChangeRequest { version, .. } => validate_change_request(connection, version),
        VersionOp::Decline { change_request, .. } => validate_decline(connection, change_request),
        VersionOp::Withdraw { change_request } => {
            validate_withdrawal(connection, author, change_request)
        }
        VersionOp::StartAuthorsGroup { .. } if *author != genesis.author => {
            Ok(Err(VersionRejection::NotItsMaker))
        }
        VersionOp::StartAuthorsGroup { .. } => Ok(Ok(())),
        VersionOp::AuthorProfile(profile) | VersionOp::AskToBeAuthor(profile) => {
            Ok(if profile.name.chars().count() > MAX_NAME_CHARS {
                Err(VersionRejection::NameTooLong)
            } else {
                Ok(())
            })
        }
        VersionOp::DeclineAuthor { request, .. } => {
            let requests = author_requests_oldest_first(connection)?;
            let is_one = requests.iter().any(|asked| asked.hash == *request);
            Ok(if is_one {
                Ok(())
            } else {
                Err(VersionRejection::AnswersNothing)
            })
        }
    }
}

fn validate_version(genesis: &Genesis, version: &Version) -> Result<(), VersionRejection> {
    match &version.parents[..] {
        [] if version.rules != genesis.rules => Err(VersionRejection::NotTheGenesisRules),
        [] | [_] => Ok(()),
        [one, other] if one != other => Ok(()),
        _ => Err(VersionRejection::TooManyParents),
    }
}

/// Looks only at what the operation waited for, so every device says the same.
fn validate_new_head_of_main(
    connection: &Connection,
    genesis: &Genesis,
    author: &Author,
    new_head_hash: &VersionHash,
    of_others: &[VersionHash],
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let graph = load_version_graph(connection)?;
    let Some(new_head) = graph.get(new_head_hash) else {
        return Ok(Err(VersionRejection::UnknownVersion));
    };
    let in_log = versions_in_log_of(connection, author)?;
    let past = graph.self_and_ancestors(*new_head_hash);
    if !past.is_subset(&in_log) {
        return Ok(Err(VersionRejection::HistoryNotInItsLog));
    }
    let their_last = last_published_by(connection, author)?;
    let takes_place_of: BTreeSet<VersionHash> =
        of_others.iter().copied().chain(their_last).collect();
    if takes_place_of.is_empty() {
        return Ok(if *author != genesis.author {
            Err(VersionRejection::NotADescendantOfMain)
        } else if new_head.parents.is_empty() {
            Ok(())
        } else {
            Err(VersionRejection::FirstVersionHasParents)
        });
    }
    let comes_from_all = takes_place_of
        .iter()
        .all(|replaced| replaced != new_head_hash && past.contains(replaced));
    if !comes_from_all {
        return Ok(Err(VersionRejection::NotADescendantOfMain));
    }
    // Each set of rules has one place in the tool's past, so the rules an
    // operation names say when it was written. None names those of no files.
    let rules_come_back = main_history(connection)?.had_replaced(new_head.rules, &takes_place_of);
    if rules_come_back && new_head.rules != RulesHash::of_no_files() {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    Ok(Ok(()))
}

/// Another root the author published does not count: publishing a new tool may
/// have stopped halfway and left one.
fn validate_change_request(
    connection: &Connection,
    version: &VersionHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let graph = load_version_graph(connection)?;
    let main = BranchHistory::new(&graph, &main_history(connection)?.versions());
    Ok(if main.first_head_is_ancestor_of(*version) {
        Ok(())
    } else {
        Err(VersionRejection::NotADescendantOfTheFirstVersion)
    })
}

/// Not whether it still waits: another author may have answered it at once, and the
/// devices must agree whichever comes first. Accepted wins, and then declined.
fn validate_decline(
    connection: &Connection,
    change_request: &OpHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let requests =
        change_requests_oldest_first(connection, |request| request.hash == *change_request)?;
    Ok(if requests.is_empty() {
        Err(VersionRejection::AnswersNothing)
    } else {
        Ok(())
    })
}

/// Not whether it still waits either: an author may answer it at once.
fn validate_withdrawal(
    connection: &Connection,
    by: &Author,
    change_request: &OpHash,
) -> rusqlite::Result<Result<(), VersionRejection>> {
    let requests =
        change_requests_oldest_first(connection, |request| request.hash == *change_request)?;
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
        if let VersionOp::Decline {
            change_request: request,
            ..
        }
        | VersionOp::DeclineAuthor { request, .. } = &received.op
        {
            dependencies.push(op_with_hash(connection, request)?.map(|stored| stored.status));
        }
        if !dependencies_have_arrived(connection, self.genesis, &received.author, &received.op)? {
            dependencies.push(None);
        }
        let status = match Verdict::from_dependencies(dependencies) {
            _ if forked => Status::Rejected,
            Verdict::Waiting => return Ok(None),
            Verdict::Rejected => Status::Rejected,
            Verdict::Ready => {
                let judged = validate(
                    connection,
                    self.genesis,
                    &received.author,
                    received.is_by_an_author,
                    &received.op,
                )?;
                match judged {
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

    /// With a head of `main`, also the ones that take its place, and with the first,
    /// the change requests that waited for one.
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
             SELECT hash, position FROM version_ops
             WHERE ?5 AND status = ?6 AND kind IN (?7, ?8)
             ORDER BY 2",
        )?;
        let version = match &op.op {
            VersionOp::Version(version) => Some(version.hash().to_string()),
            _ => None,
        };
        let is_new_head = matches!(op.op, VersionOp::SetBranchHead { .. });
        let hashes = query
            .query_map(
                params![
                    op.author.to_string(),
                    op.seq,
                    op.hash.to_string(),
                    version,
                    is_new_head,
                    Status::Received,
                    CHANGE_REQUEST_OP_TYPE,
                    SET_BRANCH_HEAD_OP_TYPE,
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
        VersionOp::Decline { change_request, .. } | VersionOp::Withdraw { change_request } => {
            (None, Some(change_request))
        }
        VersionOp::DeclineAuthor { request, .. } => (None, Some(request)),
        VersionOp::StartAuthorsGroup { .. }
        | VersionOp::AuthorProfile(_)
        | VersionOp::AskToBeAuthor(_) => (None, None),
    };
    let version_record = match op {
        VersionOp::Version(version) => Some(version),
        _ => None,
    };
    let profile = match op {
        VersionOp::AuthorProfile(profile) | VersionOp::AskToBeAuthor(profile) => Some(profile),
        _ => None,
    };
    let inserted = connection.execute(
        "INSERT OR IGNORE INTO version_ops
         (hash, author, seq, timestamp, status, kind, version, bundle, rules, parents,
          change_request, title, summary, is_by_an_author, takes_place_of,
          seen_author_changes, authors_group, name, avatar)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                 ?18, ?19)",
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
            received.is_by_an_author,
            match op {
                VersionOp::SetBranchHead { takes_place_of, .. } => {
                    Some(serde_json::json!(takes_place_of).to_string())
                }
                _ => None,
            },
            op.seen_author_changes()
                .map(|seen| serde_json::json!(seen).to_string()),
            match op {
                VersionOp::StartAuthorsGroup { creation } => Some(creation.to_string()),
                _ => None,
            },
            profile.map(|profile| profile.name.as_str()),
            profile.and_then(|profile| Some(profile.avatar?.to_string())),
        ],
    )?;
    if inserted == 0 {
        return Ok(Vec::new());
    }
    for version in versions_to_wait_for(genesis, &received.author, op) {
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
    newly_valid_ops: Vec<ReceivedVersionOp>,
) -> Result<Vec<StoreEvent>, StoreError> {
    let mut events = Vec::new();
    for received in newly_valid_ops {
        match received.op {
            VersionOp::Version(_) => {}
            VersionOp::SetBranchHead { version, .. } => {
                let published = main_history(connection)?.versions();
                let version = published.into_iter().find(|one| one.hash() == version);
                events.extend(version.map(StoreEvent::VersionPublished));
            }
            VersionOp::ChangeRequest { .. } => {
                let request = change_requests_oldest_first(connection, |request| {
                    request.hash == received.hash
                })?;
                events.extend(request.into_iter().map(StoreEvent::ChangeRequested));
            }
            VersionOp::Decline { change_request, .. } => {
                events.push(StoreEvent::ChangeRequestDeclined {
                    request: change_request,
                });
            }
            VersionOp::Withdraw { change_request } => {
                events.push(StoreEvent::ChangeRequestWithdrawn {
                    request: change_request,
                });
            }
            VersionOp::StartAuthorsGroup { .. }
            | VersionOp::AuthorProfile(_)
            | VersionOp::AskToBeAuthor(_)
            | VersionOp::DeclineAuthor { .. } => events.push(StoreEvent::AuthorsChanged),
        }
    }
    Ok(events)
}

impl VersionsStore {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Self {
        VersionsStore { tool, database }
    }

    pub fn main_history(&self) -> Result<MainHistory, StoreError> {
        Ok(main_history(&self.database.lock().connection)?)
    }

    pub fn published(&self) -> Result<Vec<Version>, StoreError> {
        Ok(self.main_history()?.versions())
    }

    /// None while whoever made the tool is its only author.
    pub fn authors_group(&self) -> Result<Option<OpHash>, StoreError> {
        let started = select_ops(
            &self.database.lock().connection,
            "status = ?1 AND kind = ?2 ORDER BY seq LIMIT 1",
            params![Status::Valid, START_AUTHORS_GROUP_OP_TYPE],
        )?;
        Ok(started
            .first()
            .and_then(|started| match &started.received.op {
                VersionOp::StartAuthorsGroup { creation } => Some(*creation),
                _ => None,
            }))
    }

    pub fn tool_authors(&self) -> Result<Vec<Author>, StoreError> {
        let authors = tool_authors(&self.database.lock().connection)?;
        Ok(if authors.is_empty() {
            vec![self.tool.genesis().author]
        } else {
            authors
        })
    }

    /// As the group of its authors says. Says whether they are others than before.
    pub(crate) fn set_tool_authors(&self, authors: &[Author]) -> Result<bool, StoreError> {
        self.database.in_one_transaction(|connection| {
            let mut authors: Vec<Author> = authors.to_vec();
            authors.sort();
            if tool_authors(connection)? == authors {
                return Ok(false);
            }
            connection.execute("DELETE FROM tool_authors", [])?;
            for author in authors {
                connection.execute(
                    "INSERT INTO tool_authors (author) VALUES (?1)",
                    [author.to_string()],
                )?;
            }
            Ok(true)
        })
    }

    /// The last each has said.
    pub fn profiles(&self) -> Result<HashMap<Author, Profile>, StoreError> {
        let said = select_ops(
            &self.database.lock().connection,
            "status = ?1 AND kind IN (?2, ?3) ORDER BY seq",
            params![
                Status::Valid,
                AUTHOR_PROFILE_OP_TYPE,
                ASK_TO_BE_AUTHOR_OP_TYPE
            ],
        )?;
        Ok(said
            .into_iter()
            .filter_map(|stored| match stored.received.op {
                VersionOp::AuthorProfile(profile) | VersionOp::AskToBeAuthor(profile) => {
                    Some((stored.received.author, profile))
                }
                _ => None,
            })
            .collect())
    }

    pub fn valid_op(&self, hash: &OpHash) -> Result<Option<VersionOp>, StoreError> {
        let stored = op_with_hash(&self.database.lock().connection, hash)?;
        Ok(stored
            .filter(|stored| stored.status == Status::Valid)
            .map(|stored| stored.received.op))
    }

    /// Also those of people who are its authors by now.
    pub fn author_requests(&self) -> Result<Vec<AuthorRequest>, StoreError> {
        Ok(author_requests_oldest_first(
            &self.database.lock().connection,
        )?)
    }

    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        Ok(change_requests_oldest_first(
            &self.database.lock().connection,
            |_| true,
        )?)
    }

    pub fn last_common_version(
        &self,
        one: VersionHash,
        other: VersionHash,
    ) -> Result<Option<Version>, StoreError> {
        let graph = load_version_graph(&self.database.lock().connection)?;
        Ok(graph.last_common_ancestor(one, other).cloned())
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
        let is_by_an_author = self.tool_authors()?.contains(author);
        let database = self.database.lock();
        let genesis = self.tool.genesis();
        validate(
            &database.connection,
            genesis,
            author,
            is_by_an_author,
            draft,
        )?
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

    /// Of the tool's authors and, for them, of whoever asks to be one.
    pub fn list_needed_avatars(&self, me: &Author) -> Result<Vec<(BlobHash, Author)>, StoreError> {
        let authors = self.tool_authors()?;
        let mut shown: HashSet<Author> = authors.iter().copied().chain([*me]).collect();
        if authors.contains(me) {
            let requests = self.author_requests()?;
            let waiting = requests.into_iter().filter(|request| !request.is_declined);
            shown.extend(waiting.map(|request| request.author));
        }
        let profiles = self.profiles()?.into_iter();
        Ok(profiles
            .filter(|(author, _)| shown.contains(author))
            .filter_map(|(author, profile)| Some((profile.avatar?, author)))
            .collect())
    }

    /// A waiting change request brings its merge base too: an author compares the
    /// two, and may no longer have it. Whoever asks does. So do versions that wait
    /// to be merged.
    pub fn list_needed_bundles(&self, me: &Author) -> Result<Vec<NeededBundle>, StoreError> {
        let am_author = self.tool_authors()?.contains(me);
        let database = self.database.lock();
        let main = main_history(&database.connection)?;
        let mut wanted: Vec<NeededBundle> = Vec::new();
        let newest = main.newest();
        for published in &newest {
            wanted.push(NeededBundle {
                bundle: published.version.bundle,
                author: published.published_by,
            });
        }
        if am_author && let [one, others @ ..] = &newest[..] {
            let graph = load_version_graph(&database.connection)?;
            for other in others {
                let common = graph.last_common_ancestor(one.version.hash(), other.version.hash());
                wanted.extend(common.map(|common| NeededBundle {
                    bundle: common.bundle,
                    author: other.published_by,
                }));
            }
        }
        let concerns_me = |request: &ReceivedVersionOp| am_author || *me == request.author;
        for request in change_requests_oldest_first(&database.connection, concerns_me)? {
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

/// Of a closed database.
pub fn tool_authors_in(path: &Path) -> Result<Vec<Author>, StoreError> {
    Ok(match open_closed_database(path)? {
        Some(connection) => tool_authors(&connection)?,
        None => Vec::new(),
    })
}

/// Of a closed database: whether a change that `author` asked for waits to be answered.
pub fn has_waiting_change_request_in(path: &Path, author: &Author) -> Result<bool, StoreError> {
    let Some(connection) = open_closed_database(path)? else {
        return Ok(false);
    };
    let theirs = change_requests_oldest_first(&connection, |request| request.author == *author)?;
    Ok(theirs
        .iter()
        .any(|request| request.state == RequestState::Waiting))
}

/// None if nothing was written since a tool can have several authors.
fn open_closed_database(path: &Path) -> Result<Option<Connection>, StoreError> {
    if !path.exists() {
        return Ok(None);
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let is_there = connection
        .prepare("SELECT 1 FROM sqlite_master WHERE name = 'tool_authors'")?
        .exists([])?;
    Ok(is_there.then_some(connection))
}

fn tool_authors(connection: &Connection) -> rusqlite::Result<Vec<Author>> {
    let mut query = connection.prepare_cached("SELECT author FROM tool_authors ORDER BY author")?;
    let authors = query.query_map([], |row| hex_column(row, 0))?;
    Ok(authors.collect::<Result<_, _>>()?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeededBundle {
    pub bundle: BundleHash,
    pub author: Author,
}

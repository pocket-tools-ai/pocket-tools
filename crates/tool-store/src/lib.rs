//! One tool's data on this device, with no network in it: what arrives is
//! handed to it, and it says what became valid, all of it as one stream of
//! `StoreEvent`s.

mod answer_store_call;
mod database;
mod draft;
mod ephemeral;
mod error;
mod events;
mod logs;
mod named_blobs;
mod operations;
mod status;
mod stored_blobs;
mod topics;
mod unsigned;
mod validation_order;
pub mod versions;

pub use database::Database;
pub use ephemeral::{EphemeralBody, EphemeralRefusal, MAX_EPHEMERAL_BYTES};
pub use error::{OwnPreviousOp, StoreError, WriteRejection};
pub use events::StoreEvent;
pub use logs::Logs;
pub use named_blobs::NamedBlob;
pub use operations::ReceivedOp;
pub use status::Status;
pub use stored_blobs::{MAX_BLOB_BYTES, StoredBlob, StoredBlobs};
pub use topics::{Topic, Topics, subscribed_ids_in};
pub use versions::{
    Branch, BranchHistory, CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, NeededBundle,
    ReceivedVersionOp, RequestState, SET_BRANCH_HEAD_OP_TYPE, VERSION_OP_TYPE, Version,
    VersionGraph, VersionOp, VersionRejection, VersionsStore,
};

use std::sync::Arc;

use database::SharedDatabase;
use operations::ToolTopicsValidator;
use tokio::sync::broadcast;
use tool::{Author, Notification, NotifyError, Op, OpHash, RulesHash, Tool, TopicId};

/// The tool's versions, its own topics with the logs of valid operations in
/// them, and what this device knows of the blobs it stored.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
    pub versions: VersionsStore,
    pub topics: Topics,
    pub logs: Logs,
    pub stored_blobs: StoredBlobs,
    events: broadcast::Sender<StoreEvent>,
}

impl ToolStore {
    pub fn new(tool: Arc<Tool>, database: Database) -> Result<Self, StoreError> {
        let database = SharedDatabase::new(database);
        // What was waiting for rules the bundle did not carry may be judged now:
        // the app has come back with a newer one. Nobody listens yet: what
        // becomes valid here is read like the rest.
        database.in_one_transaction(|connection| {
            let validator = ToolTopicsValidator::new(&tool, connection)?;
            validator.validate_waiting_for_rules(connection, &validator.rules_oldest_first)
        })?;
        Ok(ToolStore {
            versions: VersionsStore::new(tool.clone(), database.clone()),
            topics: Topics::new(tool.clone(), database.clone()),
            logs: Logs::new(database.clone()),
            stored_blobs: StoredBlobs::new(database.clone()),
            tool,
            database,
            events: broadcast::channel(events::STORE_EVENTS_BUFFER).0,
        })
    }

    pub fn tool(&self) -> &Arc<Tool> {
        &self.tool
    }

    /// Everything the store holds, copied to a database in memory: a store
    /// opened on it has this one's data and shares none of it.
    pub fn copy_in_memory(&self) -> Result<Database, StoreError> {
        Ok(self.database.lock().copy_in_memory()?)
    }

    /// Ingests an operation of one of the tool's own topics, whoever
    /// published it and in whatever order it arrives, and validates it and
    /// whatever was waiting for it. An operation this device already has
    /// changes nothing.
    pub fn receive(&self, topic: &TopicId, received: &ReceivedOp) -> Result<(), StoreError> {
        let became_valid = self.database.in_one_transaction(|connection| {
            operations::receive(&self.tool, connection, topic, received)
        })?;
        self.send_events(logs::list_grown_logs(became_valid).map(StoreEvent::LogGrew));
        self.send_events([StoreEvent::OperationIngested]);
        Ok(())
    }

    /// Ingests an operation of the versions topic, whoever published it
    /// and in whatever order it arrives, and validates it and whatever was
    /// waiting for it, in the tool's own topics too. An operation this device
    /// already has changes nothing.
    pub fn receive_version(&self, received: &ReceivedVersionOp) -> Result<(), StoreError> {
        let (version_events, operations) = self.database.in_one_transaction(|connection| {
            let versions = versions::store::receive(connection, self.tool.genesis(), received)?;
            let version_events = versions::store::events_of_valid_version_ops(
                connection,
                self.tool.genesis(),
                versions,
            )?;
            let newly_published: Vec<RulesHash> = version_events
                .iter()
                .filter_map(|event| match event {
                    StoreEvent::VersionPublished(version) => Some(version.rules),
                    _ => None,
                })
                .collect();
            let operations = ToolTopicsValidator::new(&self.tool, connection)?
                .validate_waiting_for_rules(connection, &newly_published)?;
            Ok((version_events, operations))
        })?;
        self.send_events(version_events);
        self.send_events(logs::list_grown_logs(operations).map(StoreEvent::LogGrew));
        self.send_events([StoreEvent::OperationIngested]);
        Ok(())
    }

    /// Everything that happens in the store from now on. What is there
    /// already is read from `versions` and `logs`.
    pub fn events(&self) -> broadcast::Receiver<StoreEvent> {
        self.events.subscribe()
    }

    fn send_events(&self, events: impl IntoIterator<Item = StoreEvent>) {
        for event in events {
            // Nobody may be listening.
            let _ = self.events.send(event);
        }
    }

    /// What the tool's notification makes of a valid operation of one of its
    /// own topics, for `me`: it reads what the operation's rules could.
    pub fn notification(
        &self,
        topic: &TopicId,
        op: &Op,
        me: &Author,
    ) -> Result<Result<Option<Notification>, NotifyError>, StoreError> {
        let database = self.database.lock();
        let connection = &database.connection;
        let topic_type = topics::topic_type(connection, topic)?
            .ok_or_else(|| StoreError::UnknownTopic(topic.to_string()))?;
        let rules = versions::store::published_rules_oldest_first(connection, self.tool.genesis())?;
        Ok(operations::ReadableOps::with_readable_ops(
            connection,
            topic,
            &rules,
            &op.written.rules,
            |readable| self.tool.notify(&topic_type, op, readable, me),
        )?)
    }

    /// The operation with this hash in `topic`, once it is valid here.
    pub fn valid_op(&self, topic: &TopicId, hash: &OpHash) -> Result<Option<Op>, StoreError> {
        let database = self.database.lock();
        let stored = operations::queries::op(&database.connection, hash)?;
        Ok(stored
            .filter(|stored| stored.topic == *topic && stored.status == Status::Valid)
            .map(|stored| stored.op))
    }

    pub fn last_op_of(&self, topic: &TopicId, author: &Author) -> Result<Option<Op>, StoreError> {
        let connection = &self.database.lock().connection;
        let lengths = operations::queries::log_lengths(connection, topic)?;
        let Some((_, length)) = lengths.into_iter().find(|(of, _)| of == author) else {
            return Ok(None);
        };
        let last = length.saturating_sub(1);
        let ops = operations::queries::log_range(connection, topic, author, last, length)?;
        Ok(ops.into_iter().map(|(_, op)| op).next())
    }

    /// Everyone with a valid operation in the topic.
    pub fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        if *topic == self.tool.versions_topic_id() {
            self.versions.authors()
        } else {
            self.logs.authors(topic)
        }
    }

    /// Everyone who has written in the tool: its author, and whoever has a
    /// valid operation in the versions topic or in any of the tool's own.
    pub fn every_author(&self) -> Result<Vec<Author>, StoreError> {
        let mut authors = vec![self.tool.genesis().author];
        let in_the_versions_topic = self.versions.authors()?;
        let in_its_own_topics = self.logs.authors_of_every_topic()?;
        for author in in_the_versions_topic.into_iter().chain(in_its_own_topics) {
            if !authors.contains(&author) {
                authors.push(author);
            }
        }
        Ok(authors)
    }
}

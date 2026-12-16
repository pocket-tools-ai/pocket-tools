//! One tool's data on this device, with no network in it: what arrives is
//! handed to it, and it says what became valid, all of it as one stream of
//! `StoreEvent`s.

pub mod api;
mod database;
mod draft;
mod ephemeral;
mod error;
mod events;
mod held;
mod logs;
mod named_blobs;
mod operations;
mod status;
mod stored_blobs;
mod topics;
mod unsigned;
pub mod versions;

pub use api::{Call, HostCall, StoreCall};
pub use database::{Database, DatabaseError};
pub use ephemeral::{EphemeralBody, EphemeralRefusal, MAX_EPHEMERAL_BYTES};
pub use error::{OwnPreviousOp, Rejection, StoreError};
pub use events::StoreEvent;
pub use logs::{Log, Logs};
pub use named_blobs::NamedBlob;
pub use operations::ReceivedOp;
pub use status::Status;
pub use stored_blobs::{MAX_BLOB_BYTES, StoredBlob, StoredBlobs};
pub use topics::{Topic, Topics};
pub use versions::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, ReceivedVersionOp, RequestState,
    VERSION_OP_TYPE, Version, VersionOp, VersionRejection, VersionsStore, WantedBundle,
};

use std::sync::Arc;

pub use tool::{
    Author, Op, OpHash, TopicId, WrittenOp,
    api::{LoggedOp, NewOperations, TopicLog},
};

use database::SharedDatabase;
use tokio::sync::broadcast;
use tool::{Notification, NotifyError, RulesHash, Tool};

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
        // Nobody listens yet: what becomes valid here is read like the rest.
        database.in_one_transaction(|connection| {
            operations::validate_held_for_the_bundle(&tool, connection)
        })?;
        Ok(ToolStore {
            versions: VersionsStore::new(tool.clone(), database.clone()),
            topics: Topics::new(tool.clone(), database.clone()),
            logs: Logs::new(database.clone()),
            stored_blobs: StoredBlobs::new(database.clone()),
            tool,
            database,
            events: broadcast::channel(events::KEPT).0,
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

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic_id(&self) -> TopicId {
        self.tool.versions_topic_id()
    }

    /// Takes in an operation of one of the tool's own topics, whoever
    /// published it and in whatever order it arrives, and validates it and
    /// whatever was held for it. An operation this device already has
    /// changes nothing.
    pub fn receive(&self, topic: &TopicId, received: &ReceivedOp) -> Result<(), StoreError> {
        let became_valid = self.database.in_one_transaction(|connection| {
            operations::receive(&self.tool, connection, topic, received)
        })?;
        self.tell(logs::grown(became_valid).map(StoreEvent::LogGrew));
        self.tell([StoreEvent::OperationTakenIn]);
        Ok(())
    }

    /// Takes in an operation of the versions topic, whoever published it
    /// and in whatever order it arrives, and validates it and whatever was
    /// held for it, in the tool's own topics too. An operation this device
    /// already has changes nothing.
    pub fn receive_version(&self, received: &ReceivedVersionOp) -> Result<(), StoreError> {
        let (versions, operations) = self.database.in_one_transaction(|connection| {
            let versions = versions::store::receive(connection, self.tool.genesis(), received)?;
            let newly_published: Vec<RulesHash> = versions
                .iter()
                .filter_map(|became_valid| match became_valid.op {
                    VersionOp::Version { rules, .. } => Some(rules),
                    _ => None,
                })
                .collect();
            let operations =
                operations::validate_held_naming(&self.tool, connection, &newly_published)?;
            Ok((versions, operations))
        })?;
        self.tell(versions.into_iter().map(versions::store::became_valid));
        self.tell(logs::grown(operations).map(StoreEvent::LogGrew));
        self.tell([StoreEvent::OperationTakenIn]);
        Ok(())
    }

    /// Everything that happens in the store from now on. What is there
    /// already is read from `versions` and `logs`.
    pub fn events(&self) -> broadcast::Receiver<StoreEvent> {
        self.events.subscribe()
    }

    fn tell(&self, events: impl IntoIterator<Item = StoreEvent>) {
        for event in events {
            // Nobody may be listening.
            let _ = self.events.send(event);
        }
    }

    /// What the tool's `notify.js` makes of a valid operation of one of its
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
        let rules = versions::store::rules_in_order(connection, self.tool.genesis())?;
        let readable = operations::ReadableOps::new(
            connection,
            topic,
            operations::readable_under(&rules, &op.written.rules),
        );
        let shown = self.tool.notify(&topic_type, op, &readable, me);
        readable.failed()?;
        Ok(shown)
    }

    /// Everyone with a valid operation in the topic.
    pub fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        if *topic == self.versions_topic_id() {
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

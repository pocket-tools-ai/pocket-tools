//! One tool's data on this device, with no network in it: what arrives is
//! handed to it, and it says what became valid.

pub mod api;
mod database;
mod draft;
mod ephemeral;
mod error;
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
pub use draft::Draft;
pub use ephemeral::{EphemeralBody, EphemeralRefusal, MAX_EPHEMERAL_BYTES};
pub use error::{Rejection, StoreError};
pub use logs::Logs;
pub use named_blobs::NamedBlob;
pub use operations::ReceivedOp;
pub use status::Status;
pub use stored_blobs::{MAX_BLOB_BYTES, StoredBlob, StoredBlobs};
pub use topics::{Topic, Topics};
pub use versions::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, ReceivedVersionOp, RequestState,
    VERSION_OP_TYPE, Version, VersionOp, VersionRejection, VersionsEvent, VersionsStore,
    WantedBundle,
};

use std::sync::Arc;

pub use tool::{
    Author, Op, OpHash, TopicId,
    api::{Log, LoggedOp, NewOperations, TopicLog},
};

use database::SharedDatabase;
use tokio::sync::watch;
use tool::{Genesis, RulesHash, Tool};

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
    taken_in: Arc<watch::Sender<u64>>,
}

impl ToolStore {
    /// The store of a tool that is someone's: one that is nobody's yet has
    /// no author to publish its versions, and so no data.
    pub fn new(tool: Arc<Tool>, database: Database) -> Result<Self, StoreError> {
        if tool.genesis().is_none() {
            return Err(StoreError::NobodysTool);
        }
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
            taken_in: Arc::new(watch::Sender::new(0)),
        })
    }

    pub fn tool(&self) -> &Arc<Tool> {
        &self.tool
    }

    pub(crate) fn genesis(&self) -> &Genesis {
        self.tool
            .genesis()
            .expect("a store is only made for a tool that is someone's")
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
    /// whatever was held for it. The logs that grow are announced by
    /// `logs`. An operation this device already has changes nothing.
    pub fn receive(&self, topic: &TopicId, received: &ReceivedOp) -> Result<(), StoreError> {
        let became_valid = self.database.in_one_transaction(|connection| {
            operations::receive(&self.tool, connection, topic, received)
        })?;
        self.logs.announce(became_valid);
        self.taken_in.send_modify(|taken_in| *taken_in += 1);
        Ok(())
    }

    /// Takes in an operation of the versions topic, whoever published it
    /// and in whatever order it arrives. What becomes valid is announced by
    /// the versions store, and the logs that grow with it by `logs`. An
    /// operation this device already has changes nothing.
    pub fn receive_version(&self, received: &ReceivedVersionOp) -> Result<(), StoreError> {
        let (versions, operations) = self.database.in_one_transaction(|connection| {
            let versions = versions::store::receive(connection, self.genesis(), received)?;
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
        self.versions.announce(versions);
        self.logs.announce(operations);
        self.taken_in.send_modify(|taken_in| *taken_in += 1);
        Ok(())
    }

    /// How many operations were taken in since the store was opened, valid
    /// yet or not. What becomes valid is announced by the store it belongs
    /// to; this is for whoever acts on an operation before that, as what
    /// fetches the blobs it names does.
    pub fn taken_in(&self) -> watch::Receiver<u64> {
        self.taken_in.subscribe()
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
        let genesis = self.tool.genesis();
        let mut authors: Vec<Author> = genesis.map(|genesis| genesis.author).into_iter().collect();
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

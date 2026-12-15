//! One tool's data on this device, with no network in it: what arrives is
//! handed to it, and it says what became valid.

mod database;
mod error;
pub mod operations;
mod status;
mod topic;
pub mod versions;

pub use database::{Database, DatabaseError, StoredOp};
pub use error::{Rejection, StoreError};
pub use operations::{OperationsStore, validation};
pub use status::Status;
pub use topic::Topic;
pub use versions::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, RequestState, VERSION_OP_TYPE, Version,
    VersionOp, VersionRejection, VersionsEvent, VersionsStore,
};

use std::sync::Arc;

pub use tool::{
    Op, TopicId,
    api::{Log, LoggedOp, NewOperations, TopicLog},
};

use database::SharedDatabase;
use tool::{BlobHash, Tool};

/// The tool's versions and the operations of its own topics.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    tool: Arc<Tool>,
    pub versions: VersionsStore,
    pub operations: OperationsStore,
}

impl ToolStore {
    /// The store of a tool that is someone's: one that is nobody's yet has
    /// no author to publish its versions, and so no data.
    pub fn new(tool: Arc<Tool>, database: Database) -> Result<Self, StoreError> {
        if tool.genesis().is_none() {
            return Err(StoreError::NobodysTool);
        }
        let database = SharedDatabase::new(database);
        // The versions first: the operations are validated by them.
        let versions = VersionsStore::new(tool.clone(), database.clone())?;
        let operations = OperationsStore::new(tool.clone(), database)?;
        Ok(ToolStore {
            tool,
            versions,
            operations,
        })
    }

    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic_id(&self) -> TopicId {
        self.tool.versions_topic_id()
    }

    /// Takes in an operation of the versions topic or of one of the tool's
    /// own, whoever published it and in whatever order it arrives. What
    /// becomes valid is announced by the store it belongs to. An operation
    /// this device already has changes nothing.
    pub fn receive(&self, topic: &TopicId, seq: u64, op: &Op) -> Result<(), StoreError> {
        if *topic != self.versions_topic_id() {
            return self.operations.receive(topic, seq, op);
        }
        // A new version may be the one whose rules some operations name.
        if self.versions.receive(seq, op)? {
            self.operations.validate_waiting()?;
        }
        Ok(())
    }

    /// Whether an operation that has not been refused names the blob: only
    /// those are served.
    pub fn names_blob(&self, blob: &BlobHash) -> Result<bool, StoreError> {
        Ok(self.operations.names_blob(blob)? || self.versions.names_bundle(blob)?)
    }

    /// The blobs the author's operations in the topic name, from `from` on,
    /// up to the first operation this device does not have.
    pub fn blobs_in_log(
        &self,
        topic: &TopicId,
        author: &str,
        from: u64,
    ) -> Result<Vec<BlobHash>, StoreError> {
        if *topic != self.versions_topic_id() {
            return self.operations.blobs_in_log(topic, author, from);
        }
        let bundles = self.versions.bundles_in_log(author, from)?;
        Ok(bundles
            .into_iter()
            .map(|bundle| BlobHash::from(*bundle.as_bytes()))
            .collect())
    }

    /// Everyone with a valid operation in the topic.
    pub fn authors(&self, topic: &TopicId) -> Result<Vec<String>, StoreError> {
        if *topic == self.versions_topic_id() {
            self.versions.authors()
        } else {
            self.operations.authors(topic)
        }
    }
}

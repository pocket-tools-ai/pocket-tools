//! One tool's data on this device, with no network: `tool-node` brings it what arrives.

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
    AuthorRequest, Branch, BranchHistory, CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE,
    MAX_NAME_CHARS, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, MainHistory, NeededBundle, Profile,
    PublishedVersion, ReceivedVersionOp, RequestState, SET_BRANCH_HEAD_OP_TYPE, VERSION_OP_TYPE,
    Version, VersionGraph, VersionOp, VersionRejection, VersionsStore, WITHDRAW_OP_TYPE,
    has_waiting_change_request_in, tool_authors_in,
};

use std::sync::Arc;

use database::SharedDatabase;
use operations::ToolTopicsValidator;
use tokio::sync::broadcast;
use tool::{
    Author, Notification, NotifyError, Op, OpHash, PreferredLanguages, RulesHash, Tool, TopicId,
};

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
        // A newer bundle may carry the rules some operations waited for. Nobody
        // listens to the events yet, so none are sent.
        database.in_one_transaction(|connection| {
            let validator = ToolTopicsValidator::new(&tool, connection)?;
            validator
                .validate_waiting_for_rules(connection, &validator.published_rules.oldest_first)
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

    pub fn copy_in_memory(&self) -> Result<Database, StoreError> {
        Ok(self.database.lock().copy_in_memory()?)
    }

    pub fn receive(&self, topic: &TopicId, received: &ReceivedOp) -> Result<(), StoreError> {
        let became_valid = self.database.in_one_transaction(|connection| {
            operations::receive(&self.tool, connection, topic, received)
        })?;
        self.send_events(logs::list_grown_logs(became_valid).map(StoreEvent::LogGrew));
        self.send_events([StoreEvent::OperationIngested]);
        Ok(())
    }

    pub fn receive_version(&self, received: &ReceivedVersionOp) -> Result<(), StoreError> {
        let (version_events, operations) = self.database.in_one_transaction(|connection| {
            let versions = versions::store::receive(connection, self.tool.genesis(), received)?;
            let version_events =
                versions::store::events_of_valid_version_ops(connection, versions)?;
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

    pub fn set_tool_authors(&self, authors: &[Author]) -> Result<(), StoreError> {
        if self.versions.set_tool_authors(authors)? {
            self.send_events([StoreEvent::AuthorsChanged]);
        }
        Ok(())
    }

    pub fn events(&self) -> broadcast::Receiver<StoreEvent> {
        self.events.subscribe()
    }

    fn send_events(&self, events: impl IntoIterator<Item = StoreEvent>) {
        for event in events {
            let _ = self.events.send(event);
        }
    }

    pub fn notification(
        &self,
        topic: &TopicId,
        op: &Op,
        me: &Author,
        preferred: &PreferredLanguages,
    ) -> Result<Result<Option<Notification>, NotifyError>, StoreError> {
        let database = self.database.lock();
        let connection = &database.connection;
        let topic_type = topics::topic_type(connection, topic)?
            .ok_or_else(|| StoreError::UnknownTopic(topic.to_string()))?;
        let rules = versions::store::main_history(connection)?.rules();
        let texts = self.tool.texts_for(preferred);
        Ok(operations::ReadableOps::with_readable_ops(
            connection,
            topic,
            &rules,
            &op.written.rules,
            |readable| self.tool.notify(&topic_type, op, readable, me, &texts),
        )?)
    }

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

    pub fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        if *topic == self.tool.versions_topic_id() {
            self.versions.authors()
        } else {
            self.logs.authors(topic)
        }
    }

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

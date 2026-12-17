//! The tool's own topics in the open: the ones its rules name and do not
//! mark private, which the tool reads and writes through its calls.

use std::sync::Arc;

use serde_json::Value;
use tool::{
    Author, BlobHash, LogId, Op, OpHash, TopicId,
    api::{LoggedOp, TopicLog},
};
use tool_store::{Logs, StoreError, ToolStore, Topic};

use crate::{
    Blobs, Envelope, ToolNodeError,
    envelope::{draft, take_in_envelope},
    ephemeral::Ephemeral,
    open_topic::{EphemeralPublisher, OpenTopic, OpenTopics, ephemeral_stream, send_ephemeral},
    take_in::{publish_and_take_in, take_in_what_arrives},
};

/// One of the tool's own topics in the open, as this device syncs it. Unlike
/// the versions topic, it carries short-lived messages too.
pub(crate) struct SyncedTopic {
    pub(crate) operations: OpenTopic<Envelope>,
    short_lived: EphemeralPublisher,
}

/// The tool's own topics in the open that this device syncs, with what it
/// has of them.
pub(crate) struct ToolTopics {
    pub(crate) open_topics: OpenTopics<SyncedTopic>,
    pub(crate) p2panda: Arc<p2panda::Node>,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) ephemeral: Ephemeral,
    pub(crate) me: Author,
}

impl ToolTopics {
    /// Starts syncing the topic, unless it is open already.
    pub(crate) async fn open(self: &Arc<Self>, topic: &Topic) -> Result<ToolTopic, ToolNodeError> {
        let id = topic.id();
        let opening = async {
            let (mut open, operations) = OpenTopic::open(&self.p2panda, id).await?;
            open.attach(take_in_what_arrives(
                self.store.clone(),
                id,
                operations,
                take_in_envelope,
            ));
            let (short_lived, heard) = ephemeral_stream(&self.p2panda, &id).await?;
            open.attach(self.ephemeral.listen(topic.clone(), heard));
            Ok(SyncedTopic {
                operations: open,
                short_lived,
            })
        };
        let open = self.open_topics.get_or_open(id, opening).await?;
        Ok(self.handle(id, open))
    }

    pub(crate) fn get(self: &Arc<Self>, topic_id: &TopicId) -> Option<ToolTopic> {
        let open = self.open_topics.get(topic_id)?;
        Some(self.handle(*topic_id, open))
    }

    fn handle(self: &Arc<Self>, id: TopicId, open: Arc<SyncedTopic>) -> ToolTopic {
        ToolTopic {
            topics: self.clone(),
            open,
            logs: TopicLogs {
                id,
                logs: self.store.logs.clone(),
            },
        }
    }

    /// Stops syncing the topic, if it is open.
    pub(crate) async fn close(&self, topic_id: &TopicId) {
        if let Some(open) = self.open_topics.remove(topic_id) {
            open.operations.close().await;
        }
    }

    pub(crate) async fn close_all(&self) {
        for open in self.open_topics.take_all() {
            open.operations.close().await;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Log {
    pub author: Author,
    pub ops: Vec<Op>,
}

/// What this device has of one of the tool's own topics, private or not.
pub struct TopicLogs {
    pub(crate) id: TopicId,
    pub(crate) logs: Logs,
}

impl TopicLogs {
    pub fn id(&self) -> TopicId {
        self.id
    }

    /// Every author's log in the topic, as they are now.
    pub fn whole_logs(&self) -> Result<Vec<Log>, StoreError> {
        self.all_logs()?
            .into_iter()
            .map(|log| {
                let ops = self.get_log(&log.log_id, 0, log.length)?;
                Ok(Log {
                    author: log.author,
                    ops: ops.into_iter().map(|logged| logged.op).collect(),
                })
            })
            .collect()
    }

    /// Every log of the topic with its length.
    pub fn all_logs(&self) -> Result<Vec<TopicLog>, StoreError> {
        self.logs.all_logs_for_topic(&self.id)
    }

    /// The log's operations at positions `start` up to, not including, `end`.
    pub fn get_log(
        &self,
        log_id: &LogId,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        self.logs.get_log(&self.id, log_id, start, end)
    }

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    pub fn get_log_by_timestamp(
        &self,
        log_id: &LogId,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        self.logs.get_log_by_timestamp(&self.id, log_id, start, end)
    }
}

/// One of the tool's own topics in the open, while this device syncs it.
pub struct ToolTopic {
    topics: Arc<ToolTopics>,
    open: Arc<SyncedTopic>,
    logs: TopicLogs,
}

impl ToolTopic {
    pub fn id(&self) -> TopicId {
        self.logs.id
    }

    pub fn logs(&self) -> &TopicLogs {
        &self.logs
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here, so
    /// whoever reads right after sees it. Refused until the author's version
    /// with the rules of the bundle this device runs has arrived. Every blob
    /// it names must be on this device.
    pub async fn publish(
        &self,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, ToolNodeError> {
        let topics = &self.topics;
        topics.blobs.has_all(&blobs).await?;
        let id = self.id();
        let envelope = draft(&topics.store, &topics.me, &id, op_type, payload, blobs)?;
        let publishing = self.open.operations.publish(envelope.clone());
        publish_and_take_in(&topics.store, &id, &envelope, take_in_envelope, publishing).await
    }

    /// Sends a short-lived message to whoever has the tool open on the topic.
    pub async fn send_ephemeral(
        &self,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let store = &self.topics.store;
        let body = store.outgoing_ephemeral(&self.id(), message_type, payload)?;
        send_ephemeral(&self.open.short_lived, body).await
    }
}

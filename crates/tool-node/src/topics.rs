//! The tool's own topics in the open: the ones its rules name and do not
//! mark private, which the tool reads and writes through its calls.

use std::sync::Arc;

use serde_json::Value;
use tokio::sync::broadcast;
use tool::{Author, BlobHash, OpHash, TopicId};
use tool_store::{ToolStore, Topic};

use crate::{
    Blobs, Envelope, NodeEvent, ToolNodeError,
    envelope::{ingest_envelope, validated_envelope_to_publish},
    ephemeral::receive_ephemeral_messages,
    ingest::{ingest_arriving_operations, publish_and_ingest},
    open_topic::{
        EphemeralPublisher, SyncingPublicTopic, SyncingTopics, ephemeral_stream, send_ephemeral,
    },
};

/// One of the tool's own topics in the open, as this device syncs it. Unlike
/// the versions topic, it carries short-lived messages too.
pub(crate) struct SyncedTopic {
    pub(crate) operations: SyncingPublicTopic<Envelope>,
    short_lived: EphemeralPublisher,
}

/// The tool's own topics in the open that this device syncs, with what it
/// has of them.
pub(crate) struct ToolTopics {
    pub(crate) open_topics: SyncingTopics<SyncedTopic>,
    pub(crate) p2panda: Arc<p2panda::Node>,
    pub(crate) store: ToolStore,
    pub(crate) blobs: Blobs,
    pub(crate) me: Author,
    pub(crate) events: broadcast::Sender<NodeEvent>,
}

impl ToolTopics {
    /// Starts syncing the topic, unless it is open already.
    pub(crate) async fn open(self: &Arc<Self>, topic: &Topic) -> Result<ToolTopic, ToolNodeError> {
        let id = topic.id();
        let opening = async {
            let (mut open, operations) = SyncingPublicTopic::open(&self.p2panda, id).await?;
            open.attach(ingest_arriving_operations(
                self.store.clone(),
                id,
                operations,
                ingest_envelope,
            ));
            let (short_lived, heard) = ephemeral_stream(&self.p2panda, &id).await?;
            open.attach(receive_ephemeral_messages(
                self.store.clone(),
                self.me,
                self.events.clone(),
                topic.clone(),
                heard,
            ));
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
            id,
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

/// One of the tool's own topics in the open, while this device syncs it.
pub struct ToolTopic {
    topics: Arc<ToolTopics>,
    open: Arc<SyncedTopic>,
    id: TopicId,
}

impl ToolTopic {
    pub fn id(&self) -> TopicId {
        self.id
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been ingested here, so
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
        let envelope =
            validated_envelope_to_publish(&topics.store, &topics.me, &id, op_type, payload, blobs)?;
        let publishing = self.open.operations.publish(envelope.clone());
        publish_and_ingest(&topics.store, &id, &envelope, ingest_envelope, publishing).await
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

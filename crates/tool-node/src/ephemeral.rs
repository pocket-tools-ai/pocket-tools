//! Short-lived messages: what a tool sends to whoever has it open right now,
//! such as a game's moves while both play. Never stored, never through the
//! relay, and checked against the schema of their type on both ends.

use futures_core::Stream;
use p2panda::streams::EphemeralMessage as Gossiped;
use serde::Serialize;
use serde_bytes::ByteBuf;
use serde_json::Value;
use tokio::{sync::broadcast, task::AbortHandle};
use tokio_stream::StreamExt;
use tool::Author;
use tool_store::{EphemeralBody, MAX_EPHEMERAL_BYTES, ToolStore, Topic};

use crate::{NodeEvent, TopicId, p2panda_ids::author};

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralMessage {
    pub topic_id: TopicId,
    pub author: Author,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub message_type: String,
    pub payload: Value,
}

/// What hearing any topic's short-lived messages needs.
#[derive(Clone)]
pub(crate) struct Ephemeral {
    pub(crate) store: ToolStore,
    pub(crate) me: Author,
    pub(crate) events: broadcast::Sender<NodeEvent>,
}

impl Ephemeral {
    /// Hears the topic's short-lived messages as they arrive, until the
    /// task it gives is aborted.
    pub(crate) fn listen(
        &self,
        topic: Topic,
        mut arriving: impl Stream<Item = Gossiped<ByteBuf>> + Send + Unpin + 'static,
    ) -> AbortHandle {
        let this = self.clone();
        let listening = tokio::spawn(async move {
            while let Some(gossiped) = arriving.next().await {
                if let Some(message) = this.accept(&topic, &gossiped) {
                    // Nobody listening is fine: the message was for whoever was.
                    let _ = this.events.send(NodeEvent::EphemeralHeard(message));
                }
            }
        });
        listening.abort_handle()
    }

    /// The message as tools see it, if someone else sent it, under a version
    /// whose rules this device's interface reads, its type exists there and
    /// its payload fits the schema.
    fn accept(&self, topic: &Topic, gossiped: &Gossiped<ByteBuf>) -> Option<EphemeralMessage> {
        let author = author(&gossiped.author());
        // What this device sent is already known to the tool that sent it.
        if author == self.me {
            return None;
        }
        let bytes = gossiped.body();
        if bytes.len() > MAX_EPHEMERAL_BYTES {
            return None;
        }
        let body: EphemeralBody = serde_json::from_slice(bytes).ok()?;
        // Under rules the tool's author published, and this device carries.
        let versions = self.store.versions.published().ok()?;
        versions
            .iter()
            .find(|version| version.rules == body.rules)?;
        self.store
            .validate_ephemeral(
                &body.rules,
                &topic.topic_type,
                &body.message_type,
                &body.payload,
            )
            .ok()?;
        Some(EphemeralMessage {
            topic_id: topic.id,
            author,
            timestamp: gossiped.timestamp(),
            message_type: body.message_type,
            payload: body.payload,
        })
    }
}

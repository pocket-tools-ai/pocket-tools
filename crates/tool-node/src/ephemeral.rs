//! Short-lived messages: never stored, and never sent through the relay.

use futures_core::Stream;
use p2panda::streams::EphemeralMessage as Gossiped;
use serde::Serialize;
use serde_bytes::ByteBuf;
use serde_json::Value;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tool::Author;
use tool_store::{EphemeralBody, MAX_EPHEMERAL_BYTES, ToolStore, Topic};

use crate::{
    NodeEvent, TopicId,
    open_topic::{Task, spawn},
    p2panda_ids::author,
};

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

pub(crate) fn receive_ephemeral_messages(
    store: ToolStore,
    me: Author,
    events: broadcast::Sender<NodeEvent>,
    topic: Topic,
    mut arriving: impl Stream<Item = Gossiped<ByteBuf>> + Send + Unpin + 'static,
) -> Task {
    spawn(async move {
        while let Some(gossiped) = arriving.next().await {
            if let Some(message) = validate_received_message(&store, &me, &topic, &gossiped) {
                let _ = events.send(NodeEvent::EphemeralReceived(message));
            }
        }
    })
}

fn validate_received_message(
    store: &ToolStore,
    me: &Author,
    topic: &Topic,
    gossiped: &Gossiped<ByteBuf>,
) -> Option<EphemeralMessage> {
    let author = author(&gossiped.author());
    // What this device sent is already known to the tool that sent it.
    if author == *me {
        return None;
    }
    let bytes = gossiped.body();
    if bytes.len() > MAX_EPHEMERAL_BYTES {
        return None;
    }
    let body: EphemeralBody = serde_json::from_slice(bytes).ok()?;
    // The tool's author must have published the rules it was sent under.
    let versions = store.versions.published().ok()?;
    versions
        .iter()
        .find(|version| version.rules == body.rules)?;
    store
        .validate_ephemeral(
            &body.rules,
            topic.topic_type(),
            &body.message_type,
            &body.payload,
        )
        .ok()?;
    Some(EphemeralMessage {
        topic_id: topic.id(),
        author,
        timestamp: gossiped.timestamp(),
        message_type: body.message_type,
        payload: body.payload,
    })
}

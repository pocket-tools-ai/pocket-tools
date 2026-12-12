//! Short-lived messages: what a tool sends to whoever has it open right now,
//! such as a game's moves while both play. Never stored, never through the
//! mailbox, and checked against the schema of their type on both ends.

use std::sync::Arc;

use p2panda::streams::{EphemeralMessage as Gossiped, EphemeralStreamPublisher};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use serde_json::Value;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tool::Rejection;

use crate::{
    NodeError, Subscription, ToolNode, ToolNodeError, Topic, TopicId, space::PrivateSpace,
    tool_store::ToolStore,
};

/// What a short-lived message may weigh, as JSON.
pub const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;
/// How many messages wait for a slow listener before the oldest are dropped.
const BUFFERED_MESSAGES: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralMessage {
    pub topic_id: TopicId,
    pub author: String,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub message_type: String,
    pub payload: Value,
}

/// The body that travels: raw JSON bytes, since p2panda's subscription stalls
/// on anything that does not decode into the type it expects.
#[derive(Serialize, Deserialize)]
struct Body {
    #[serde(rename = "type")]
    message_type: String,
    payload: Value,
    /// The hash of the rules it was sent under, like an operation's.
    rules: String,
}

pub(crate) struct Ephemeral {
    publishers:
        tokio::sync::Mutex<std::collections::HashMap<TopicId, EphemeralStreamPublisher<ByteBuf>>>,
    received: broadcast::Sender<EphemeralMessage>,
}

impl Ephemeral {
    pub async fn close(&self) {
        self.publishers.lock().await.clear();
    }
}

impl Default for Ephemeral {
    fn default() -> Self {
        Ephemeral {
            publishers: Default::default(),
            received: broadcast::channel(BUFFERED_MESSAGES).0,
        }
    }
}

/// Apart from the topic's own, so short-lived messages never mix with the
/// operations synced on it.
fn gossip_topic(topic_id: &TopicId) -> p2panda::Topic {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ephemeral");
    hasher.update(topic_id.as_bytes());
    p2panda::Topic::from(*hasher.finalize().as_bytes())
}

/// Who may send in a private topic: the members who may also write in it.
fn may_write(space: &PrivateSpace, author: &str) -> bool {
    space.members.borrow().iter().any(|member| {
        member.member == author && matches!(member.access.as_str(), "write" | "manage")
    })
}

fn validate_message(
    store: &ToolStore,
    rules: &str,
    topic_type: &str,
    message_type: &str,
    payload: &Value,
) -> Result<(), NodeError> {
    store
        .tool()
        .validate_ephemeral(rules, topic_type, message_type, payload)
        .map_err(|rejection| match rejection {
            Rejection::UnknownOpType(unknown) => NodeError::from(unknown),
            Rejection::Schema(mismatch) => NodeError::EphemeralRefused(mismatch.to_string()),
            other => NodeError::EphemeralRefused(other.to_string()),
        })
}

impl ToolNode {
    /// Starts receiving the topic's short-lived messages, for as long as the
    /// node runs.
    pub(crate) async fn listen_ephemeral(
        &self,
        topic: &Topic,
        space: Option<Arc<PrivateSpace>>,
    ) -> Result<(), ToolNodeError> {
        let (publisher, mut subscription) = self
            .p2panda
            .ephemeral_stream::<ByteBuf>(gossip_topic(&topic.id))
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        self.ephemeral
            .publishers
            .lock()
            .await
            .insert(topic.id, publisher);
        let store = self.store.clone();
        let me = self.author();
        let received = self.ephemeral.received.clone();
        let topic = topic.clone();
        self.tasks.lock().await.push(tokio::spawn(async move {
            while let Some(gossiped) = subscription.next().await {
                if let Some(message) = accept(&store, &topic, space.as_deref(), &me, &gossiped) {
                    // Nobody listening is fine: the message was for whoever was.
                    let _ = received.send(message);
                }
            }
        }));
        Ok(())
    }

    /// Sends a short-lived message to whoever has the tool open on the topic.
    pub async fn send_ephemeral(
        &self,
        topic_id: &TopicId,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let topic_type = self
            .store
            .topic_type(topic_id)?
            .ok_or_else(|| NodeError::UnknownTopic(topic_id.to_string()))?;
        if !self.store.can_write()? {
            return Err(NodeError::NoVersion.into());
        }
        let rules = self.store.tool().rules_hash().to_string();
        validate_message(&self.store, &rules, &topic_type, message_type, &payload)?;
        if let Some(Subscription::Space(space)) = self.subscriptions.lock().await.get(topic_id)
            && !may_write(space, &self.author())
        {
            return Err(NodeError::EphemeralRefused(
                "only members who may write in a private topic can send in it".to_string(),
            )
            .into());
        }
        let body = serde_json::to_vec(&Body {
            message_type: message_type.to_string(),
            payload,
            rules,
        })
        .map_err(|error| NodeError::EphemeralRefused(error.to_string()))?;
        if body.len() > MAX_EPHEMERAL_BYTES {
            return Err(NodeError::EphemeralRefused(format!(
                "it weighs {} bytes, and short-lived messages take up to {MAX_EPHEMERAL_BYTES}",
                body.len()
            ))
            .into());
        }
        let publishers = self.ephemeral.publishers.lock().await;
        let publisher = publishers
            .get(topic_id)
            .ok_or_else(|| NodeError::UnknownTopic(topic_id.to_string()))?;
        publisher
            .publish(ByteBuf::from(body))
            .await
            .map_err(|error| ToolNodeError::Publish(error.to_string()))
    }

    /// Every short-lived message this node accepts from now on, from any topic.
    pub fn ephemeral_messages(&self) -> broadcast::Receiver<EphemeralMessage> {
        self.ephemeral.received.subscribe()
    }
}

/// The message as tools see it, if someone else sent it, under a version
/// whose rules this device's interface reads, its type exists there, its
/// payload fits the schema and, in a private topic, its author may write
/// there.
fn accept(
    store: &ToolStore,
    topic: &Topic,
    space: Option<&PrivateSpace>,
    me: &str,
    gossiped: &Gossiped<ByteBuf>,
) -> Option<EphemeralMessage> {
    let author = gossiped.author().to_hex();
    // What this device sent is already known to the tool that sent it.
    if author == me {
        return None;
    }
    if space.is_some_and(|space| !may_write(space, &author)) {
        return None;
    }
    let bytes = gossiped.body();
    if bytes.len() > MAX_EPHEMERAL_BYTES {
        return None;
    }
    let body: Body = serde_json::from_slice(bytes).ok()?;
    // Under rules the tool's author published, and this device carries.
    let rules = body.rules.parse::<tool::RulesHash>().ok()?;
    let versions = store.versions().ok()?;
    versions.iter().find(|version| version.rules == rules)?;
    validate_message(
        store,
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

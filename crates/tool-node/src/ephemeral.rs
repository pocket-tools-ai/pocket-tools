//! Short-lived messages: what a tool sends to whoever has it open right now,
//! such as a game's moves while both play. Never stored, never through the
//! relay, and checked against the schema of their type on both ends.

use std::sync::Arc;

use p2panda::streams::{EphemeralMessage as Gossiped, EphemeralStreamPublisher};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use serde_json::Value;
use tokio::{sync::broadcast, task::AbortHandle};
use tokio_stream::StreamExt;
use tool::Rejection;

use crate::{
    Envelope, StoreError, ToolNode, ToolNodeError, ToolStore, Topic, TopicId, spaces::PrivateSpace,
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

/// What listening to any topic's short-lived messages needs.
#[derive(Clone)]
pub(crate) struct Ephemeral {
    store: ToolStore,
    me: String,
    received: broadcast::Sender<EphemeralMessage>,
}

impl Ephemeral {
    pub(crate) fn new(store: ToolStore, me: String) -> Self {
        Ephemeral {
            store,
            me,
            received: broadcast::channel(BUFFERED_MESSAGES).0,
        }
    }

    /// Starts receiving the topic's short-lived messages, until the task it
    /// gives is aborted. Gives what sends them, too.
    pub(crate) async fn listen(
        &self,
        p2panda: &p2panda::Node,
        topic: &Topic,
        space: Option<Arc<PrivateSpace<Envelope>>>,
    ) -> Result<(EphemeralStreamPublisher<ByteBuf>, AbortHandle), ToolNodeError> {
        let (publisher, mut subscription) = p2panda
            .ephemeral_stream::<ByteBuf>(gossip_topic(&topic.id))
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let (this, topic) = (self.clone(), topic.clone());
        let listening = tokio::spawn(async move {
            while let Some(gossiped) = subscription.next().await {
                if let Some(message) = this.accept(&topic, space.as_deref(), &gossiped) {
                    // Nobody listening is fine: the message was for whoever was.
                    let _ = this.received.send(message);
                }
            }
        });
        Ok((publisher, listening.abort_handle()))
    }

    /// The message as tools see it, if someone else sent it, under a version
    /// whose rules this device's interface reads, its type exists there, its
    /// payload fits the schema and, in a private topic, its author may write
    /// there.
    fn accept(
        &self,
        topic: &Topic,
        space: Option<&PrivateSpace<Envelope>>,
        gossiped: &Gossiped<ByteBuf>,
    ) -> Option<EphemeralMessage> {
        let author = gossiped.author().to_hex();
        // What this device sent is already known to the tool that sent it.
        if author == self.me {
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
        let versions = self.store.versions.published().ok()?;
        versions.iter().find(|version| version.rules == rules)?;
        validate_message(
            &self.store,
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

/// Apart from the topic's own, so short-lived messages never mix with the
/// operations synced on it.
fn gossip_topic(topic_id: &TopicId) -> p2panda::Topic {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ephemeral");
    hasher.update(topic_id.as_bytes());
    p2panda::Topic::from(*hasher.finalize().as_bytes())
}

/// Who may send in a private topic: the members who may also write in it.
fn may_write(space: &PrivateSpace<Envelope>, author: &str) -> bool {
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
) -> Result<(), StoreError> {
    store
        .tool()
        .validate_ephemeral(rules, topic_type, message_type, payload)
        .map_err(|rejection| match rejection {
            Rejection::UnknownOpType(unknown) => StoreError::from(unknown),
            Rejection::Schema(mismatch) => StoreError::EphemeralRefused(mismatch.to_string()),
            other => StoreError::EphemeralRefused(other.to_string()),
        })
}

impl ToolNode {
    /// Sends a short-lived message to whoever has the tool open on the topic.
    pub async fn send_ephemeral(
        &self,
        topic_id: &TopicId,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let store = self.store();
        let topic_type = store
            .operations
            .topic_type(topic_id)?
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        if !store.versions.can_write()? {
            return Err(StoreError::NoVersion.into());
        }
        let rules = store.tool().rules_hash().to_string();
        validate_message(store, &rules, &topic_type, message_type, &payload)?;
        let in_the_open = self.topics.get(topic_id).await;
        let in_a_space = self.spaces.get(topic_id).await;
        if let Some(open) = &in_a_space
            && !may_write(&open.space, &self.author())
        {
            return Err(StoreError::EphemeralRefused(
                "only members who may write in a private topic can send in it".to_string(),
            )
            .into());
        }
        let body = serde_json::to_vec(&Body {
            message_type: message_type.to_string(),
            payload,
            rules,
        })
        .map_err(|error| StoreError::EphemeralRefused(error.to_string()))?;
        if body.len() > MAX_EPHEMERAL_BYTES {
            return Err(StoreError::EphemeralRefused(format!(
                "it weighs {} bytes, and short-lived messages take up to {MAX_EPHEMERAL_BYTES}",
                body.len()
            ))
            .into());
        }
        match (&in_the_open, &in_a_space) {
            (Some(open), _) => open.send_ephemeral(body).await,
            (_, Some(open)) => open.send_ephemeral(body).await,
            _ => Err(StoreError::UnknownTopic(topic_id.to_string()).into()),
        }
    }

    /// Every short-lived message this node accepts from now on, from any topic.
    pub fn ephemeral_messages(&self) -> broadcast::Receiver<EphemeralMessage> {
        self.ephemeral.received.subscribe()
    }
}

//! Short-lived messages: what a tool sends to whoever has it open right now,
//! such as a game's moves while both play. Never stored, never through the
//! relay, and checked against the schema of their type on both ends.

use std::sync::Arc;

use p2panda::streams::EphemeralMessage as Gossiped;
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use serde_json::Value;
use tokio::{sync::broadcast, task::AbortHandle};
use tokio_stream::StreamExt;
use tool::{Author, Rejection, RulesHash};

use crate::{
    Envelope, StoreError, ToolStore, Topic, TopicId, open_topic::EphemeralSubscription,
    p2panda_ids::author, spaces::PrivateSpace,
};

/// What a short-lived message may weigh, as JSON.
pub const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;
/// How many messages wait for a slow listener before the oldest are dropped.
const BUFFERED_MESSAGES: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralMessage {
    pub topic_id: TopicId,
    pub author: Author,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub message_type: String,
    pub payload: Value,
}

#[derive(Serialize, Deserialize)]
struct Body {
    #[serde(rename = "type")]
    message_type: String,
    payload: Value,
    /// The hash of the rules it was sent under, like an operation's.
    rules: RulesHash,
}

/// What sending and hearing any topic's short-lived messages needs.
#[derive(Clone)]
pub(crate) struct Ephemeral {
    store: ToolStore,
    me: Author,
    received: broadcast::Sender<EphemeralMessage>,
}

impl Ephemeral {
    pub(crate) fn new(store: ToolStore, me: Author) -> Self {
        Ephemeral {
            store,
            me,
            received: broadcast::channel(BUFFERED_MESSAGES).0,
        }
    }

    /// Every short-lived message accepted from now on, from any topic.
    pub(crate) fn messages(&self) -> broadcast::Receiver<EphemeralMessage> {
        self.received.subscribe()
    }

    /// Hears the topic's short-lived messages as they arrive, until the
    /// task it gives is aborted.
    pub(crate) fn listen(
        &self,
        topic: Topic,
        space: Option<Arc<PrivateSpace<Envelope>>>,
        mut arriving: EphemeralSubscription,
    ) -> AbortHandle {
        let this = self.clone();
        let listening = tokio::spawn(async move {
            while let Some(gossiped) = arriving.next().await {
                if let Some(message) = this.accept(&topic, space.as_deref(), &gossiped) {
                    // Nobody listening is fine: the message was for whoever was.
                    let _ = this.received.send(message);
                }
            }
        });
        listening.abort_handle()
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
        let author = author(&gossiped.author());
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
        let versions = self.store.versions.published().ok()?;
        versions
            .iter()
            .find(|version| version.rules == body.rules)?;
        self.validate_message(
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

    /// The message as it travels from this device, written under the rules
    /// of the bundle it runs: refused unless it fits the schema of its type
    /// and, in a private topic, this device may write there.
    pub(crate) fn outgoing(
        &self,
        topic_id: &TopicId,
        space: Option<&PrivateSpace<Envelope>>,
        message_type: &str,
        payload: Value,
    ) -> Result<Vec<u8>, StoreError> {
        let topic_type = self
            .store
            .operations
            .topic_type(topic_id)?
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        if !self.store.versions.can_write()? {
            return Err(StoreError::NoVersion);
        }
        let rules = self.store.tool().rules_hash();
        self.validate_message(&rules, &topic_type, message_type, &payload)?;
        if space.is_some_and(|space| !may_write(space, &self.me)) {
            return Err(StoreError::EphemeralRefused(
                "only members who may write in a private topic can send in it".to_string(),
            ));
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
            )));
        }
        Ok(body)
    }

    fn validate_message(
        &self,
        rules: &RulesHash,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), StoreError> {
        self.store
            .tool()
            .validate_ephemeral(rules, topic_type, message_type, payload)
            .map_err(|rejection| match rejection {
                Rejection::UnknownOpType(unknown) => StoreError::from(unknown),
                Rejection::Schema(mismatch) => StoreError::EphemeralRefused(mismatch.to_string()),
                other => StoreError::EphemeralRefused(other.to_string()),
            })
    }
}

/// Who may send in a private topic: the members who may also write in it.
fn may_write(space: &PrivateSpace<Envelope>, author: &Author) -> bool {
    space.members.borrow().iter().any(|member| {
        member.member == *author && matches!(member.access.as_str(), "write" | "manage")
    })
}

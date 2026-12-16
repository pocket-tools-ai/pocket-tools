//! Topics in the open that this device syncs, whatever they carry: only
//! what p2panda does with them. What their operations mean is up to whoever
//! opens them.

use std::{collections::HashMap, fmt::Debug, sync::Arc};

use p2panda::{
    operation::Header,
    streams::{
        EphemeralStreamPublisher, EphemeralStreamSubscription, StreamFrom, StreamPublisher,
        StreamSubscription,
    },
};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use tokio::{
    sync::{Mutex, MutexGuard},
    task::AbortHandle,
};
use tool::TopicId;

use crate::{ToolNodeError, p2panda_ids::p2panda_topic};

/// What p2panda carries in a topic.
pub(crate) trait Payload:
    Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

impl<M> Payload for M where
    M: Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

pub(crate) fn publish_error(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Publish(error.to_string())
}

/// What this device just published in a topic, which nobody else publishes
/// in until this is let go: whoever deals with it meanwhile sees this
/// device's own operations in the order of its log.
pub(crate) struct Published<'a> {
    pub header: Header,
    pub in_log_order: MutexGuard<'a, ()>,
}

/// Raw bytes, since p2panda's subscription stalls on anything that does not
/// decode into the type it expects.
pub(crate) type EphemeralPublisher = EphemeralStreamPublisher<ByteBuf>;
pub(crate) type EphemeralSubscription = EphemeralStreamSubscription<ByteBuf>;

/// Apart from the topic's own, so short-lived messages never mix with the
/// operations synced on it.
fn gossip_topic(topic_id: &TopicId) -> p2panda::Topic {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ephemeral");
    hasher.update(topic_id.as_bytes());
    p2panda::Topic::from(*hasher.finalize().as_bytes())
}

pub(crate) async fn ephemeral_stream(
    p2panda: &p2panda::Node,
    topic_id: &TopicId,
) -> Result<(EphemeralPublisher, EphemeralSubscription), ToolNodeError> {
    p2panda
        .ephemeral_stream::<ByteBuf>(gossip_topic(topic_id))
        .await
        .map_err(|error| ToolNodeError::Spawn(error.to_string()))
}

/// A topic in the open, synced while this is kept.
pub(crate) struct OpenTopic<M> {
    publisher: StreamPublisher<M>,
    publishing: Mutex<()>,
    ephemeral: EphemeralPublisher,
    /// What whoever opened the topic runs on it, for as long as it is open.
    tasks: Vec<AbortHandle>,
}

impl<M: Payload> OpenTopic<M> {
    /// Starts syncing the topic. Gives its operations and its short-lived
    /// messages as they arrive, for whoever opened it to deal with.
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
    ) -> Result<(Self, StreamSubscription<M>, EphemeralSubscription), ToolNodeError> {
        let (publisher, operations) = p2panda
            .stream_from::<M>(p2panda_topic(&topic_id), StreamFrom::Frontier, None)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let (ephemeral, ephemeral_messages) = ephemeral_stream(p2panda, &topic_id).await?;
        let open = OpenTopic {
            publisher,
            publishing: Mutex::default(),
            ephemeral,
            tasks: Vec::new(),
        };
        Ok((open, operations, ephemeral_messages))
    }

    /// From now on the task runs until the topic closes.
    pub(crate) fn attach(&mut self, task: AbortHandle) {
        self.tasks.push(task);
    }

    /// What takes in operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.publisher.clone()
    }

    /// Signs the message as this device's author.
    pub(crate) async fn publish(&self, message: M) -> Result<Published<'_>, ToolNodeError> {
        let in_log_order = self.publishing.lock().await;
        let processed = self
            .publisher
            .publish(message)
            .await
            .map_err(publish_error)?
            .await
            .map_err(publish_error)?;
        if processed.is_failed() {
            return Err(publish_error("p2panda could not process it"));
        }
        Ok(Published {
            header: processed.header().clone(),
            in_log_order,
        })
    }

    pub(crate) async fn send_ephemeral(&self, body: Vec<u8>) -> Result<(), ToolNodeError> {
        self.ephemeral
            .publish(ByteBuf::from(body))
            .await
            .map_err(publish_error)
    }

    pub(crate) async fn close(&self) {
        for task in &self.tasks {
            task.abort();
        }
        let _ = self.publisher.close().await;
    }
}

/// The topics in the open that this device syncs, by their id.
pub(crate) struct OpenTopics<M>(Mutex<HashMap<TopicId, Arc<OpenTopic<M>>>>);

impl<M> Default for OpenTopics<M> {
    fn default() -> Self {
        OpenTopics(Mutex::default())
    }
}

impl<M> OpenTopics<M> {
    pub(crate) async fn get(&self, topic_id: &TopicId) -> Option<Arc<OpenTopic<M>>> {
        self.0.lock().await.get(topic_id).cloned()
    }

    /// The topic, opened with `opening` unless it is open already. Locked
    /// until it is among the open ones, so nobody opens it twice.
    pub(crate) async fn get_or_open(
        &self,
        topic_id: TopicId,
        opening: impl Future<Output = Result<OpenTopic<M>, ToolNodeError>>,
    ) -> Result<Arc<OpenTopic<M>>, ToolNodeError> {
        let mut open = self.0.lock().await;
        if let Some(already) = open.get(&topic_id) {
            return Ok(already.clone());
        }
        let opened = Arc::new(opening.await?);
        open.insert(topic_id, opened.clone());
        Ok(opened)
    }

    pub(crate) async fn ids(&self) -> Vec<TopicId> {
        self.0.lock().await.keys().copied().collect()
    }

    pub(crate) async fn take_all(&self) -> Vec<Arc<OpenTopic<M>>> {
        self.0.lock().await.drain().map(|(_, open)| open).collect()
    }
}

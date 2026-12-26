//! Topics in the open that this device syncs, whatever they carry: only
//! what p2panda does with them. What their operations mean is up to whoever
//! opens them.

use std::{
    collections::{BTreeSet, HashMap},
    fmt::Debug,
    sync::Arc,
};

use p2panda::{
    operation::Header,
    streams::{
        EphemeralStreamPublisher, EphemeralStreamSubscription, StreamFrom, StreamPublisher,
        StreamSubscription,
    },
};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use tokio::sync::{Mutex, MutexGuard, OnceCell, watch};
use tokio_util::task::AbortOnDropHandle;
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

pub(crate) type Task = AbortOnDropHandle<()>;

pub(crate) fn spawn(task: impl Future<Output = ()> + Send + 'static) -> Task {
    AbortOnDropHandle::new(tokio::spawn(task))
}

/// What this device just published in a topic, which nobody else publishes
/// in until this is let go: whoever deals with it meanwhile sees this
/// device's own operations in the order of its log.
pub(crate) struct Published<'a> {
    pub header: Header,
    pub publishing_lock: MutexGuard<'a, ()>,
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
        .map_err(ToolNodeError::spawn)
}

pub(crate) async fn send_ephemeral(
    publisher: &EphemeralPublisher,
    body: Vec<u8>,
) -> Result<(), ToolNodeError> {
    publisher
        .publish(ByteBuf::from(body))
        .await
        .map_err(ToolNodeError::publish)
}

/// A topic in the open, synced while this is kept.
pub(crate) struct SyncingPublicTopic<M> {
    publisher: StreamPublisher<M>,
    publishing: Mutex<()>,
    tasks: Vec<Task>,
}

impl<M: Payload> SyncingPublicTopic<M> {
    /// Starts syncing the topic. Gives its operations as they arrive, for
    /// whoever opened it to deal with.
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
    ) -> Result<(Self, StreamSubscription<M>), ToolNodeError> {
        let (publisher, operations) = p2panda
            .stream_from::<M>(p2panda_topic(&topic_id), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::spawn)?;
        let open = SyncingPublicTopic {
            publisher,
            publishing: Mutex::default(),
            tasks: Vec::new(),
        };
        Ok((open, operations))
    }

    /// From now on the task runs until the topic is let go of.
    pub(crate) fn attach(&mut self, task: Task) {
        self.tasks.push(task);
    }

    /// What ingests operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.publisher.clone()
    }

    /// Signs the message as this device's author.
    pub(crate) async fn publish(&self, message: M) -> Result<Published<'_>, ToolNodeError> {
        let publishing_lock = self.publishing.lock().await;
        let processed = self
            .publisher
            .publish(message)
            .await
            .map_err(ToolNodeError::publish)?
            .await
            .map_err(ToolNodeError::publish)?;
        if processed.is_failed() {
            return Err(ToolNodeError::NotProcessed);
        }
        Ok(Published {
            header: processed.header().clone(),
            publishing_lock,
        })
    }

    /// Ends p2panda's sync of the topic, so it can be opened again at once.
    pub(crate) async fn close(&self) {
        let _ = self.publisher.close().await;
    }
}

/// What this device syncs of each topic, private or not, by the topic's
/// id. Each topic opens once, however many ask for it at the same time,
/// and opening one keeps nobody from the others.
pub(crate) struct SyncingTopics<T> {
    by_id: std::sync::Mutex<HashMap<TopicId, Arc<OnceCell<Arc<T>>>>>,
    open_ids: watch::Sender<BTreeSet<TopicId>>,
}

impl<T> Default for SyncingTopics<T> {
    fn default() -> Self {
        SyncingTopics {
            by_id: std::sync::Mutex::default(),
            open_ids: watch::Sender::default(),
        }
    }
}

impl<T> SyncingTopics<T> {
    fn by_id(&self) -> std::sync::MutexGuard<'_, HashMap<TopicId, Arc<OnceCell<Arc<T>>>>> {
        self.by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn get(&self, topic_id: &TopicId) -> Option<Arc<T>> {
        self.by_id().get(topic_id)?.get().cloned()
    }

    /// The topic, opened with `opening` unless it is open already. A topic
    /// that failed to open is opened again the next time it is asked for.
    pub(crate) async fn get_or_open(
        &self,
        topic_id: TopicId,
        opening: impl Future<Output = Result<T, ToolNodeError>>,
    ) -> Result<Arc<T>, ToolNodeError> {
        let cell = self.by_id().entry(topic_id).or_default().clone();
        let open = cell
            .get_or_try_init(|| async { opening.await.map(Arc::new) })
            .await?
            .clone();
        // Unless it was let go of while it opened.
        let still_held = self
            .by_id()
            .get(&topic_id)
            .is_some_and(|held| Arc::ptr_eq(held, &cell));
        if still_held {
            self.open_ids.send_if_modified(|ids| ids.insert(topic_id));
        }
        Ok(open)
    }

    /// Lets go of the topic, which then stops once nobody else holds it.
    pub(crate) fn remove(&self, topic_id: &TopicId) -> Option<Arc<T>> {
        let removed = self.by_id().remove(topic_id)?.get().cloned();
        self.open_ids.send_if_modified(|ids| ids.remove(topic_id));
        removed
    }

    pub(crate) fn take_all(&self) -> Vec<Arc<T>> {
        let all: Vec<_> = self.by_id().drain().collect();
        self.open_ids.send_replace(BTreeSet::new());
        all.into_iter()
            .filter_map(|(_, cell)| cell.get().cloned())
            .collect()
    }

    /// The ids of the topics open now, as they change.
    pub(crate) fn open_ids(&self) -> watch::Receiver<BTreeSet<TopicId>> {
        self.open_ids.subscribe()
    }
}

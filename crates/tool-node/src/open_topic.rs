//! Topics in the open that this device syncs, whatever they carry.

use std::{collections::HashMap, fmt::Debug, sync::Arc};

use futures::Stream;
use p2panda::{
    operation::Header,
    streams::{EphemeralStreamPublisher, StreamEvent, StreamFrom, StreamPublisher},
};
use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;
use tokio::{sync::Mutex, task::AbortHandle};
use tokio_stream::StreamExt;
use tool::TopicId;

use crate::{
    ToolNodeError,
    envelope::{p2panda_topic, publish_error},
    spaces::PrivateSpace,
};

/// What p2panda carries in a topic.
pub(crate) trait Payload:
    Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

impl<M> Payload for M where
    M: Serialize + for<'a> Deserialize<'a> + Clone + Debug + Send + Sync + 'static
{
}

/// What is done with each operation of a topic, whoever wrote it: this
/// device or another. The same operation can come more than once: when it
/// is published and again when it comes back through the topic, and again
/// after a crash. A second time must change nothing.
pub(crate) type OnOperation<M> =
    Arc<dyn Fn(&Header, &M) -> Result<(), ToolNodeError> + Send + Sync>;

/// A topic in the open, synced while this is kept.
pub(crate) struct OpenTopic<M> {
    publisher: StreamPublisher<M>,
    on_operation: OnOperation<M>,
    /// Held while this device publishes, so its own operations are dealt
    /// with in the order of its log.
    publishing: Mutex<()>,
    ephemeral: EphemeralStreamPublisher<ByteBuf>,
    /// Receiving its operations, and listening to its short-lived messages.
    tasks: Vec<AbortHandle>,
}

impl<M: Payload> OpenTopic<M> {
    /// Starts syncing the topic. `ephemeral` sends its short-lived messages,
    /// which are heard for as long as `listening` runs.
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
        on_operation: OnOperation<M>,
        ephemeral: EphemeralStreamPublisher<ByteBuf>,
        listening: AbortHandle,
    ) -> Result<Self, ToolNodeError> {
        let (publisher, operations) = p2panda
            .stream_from::<M>(p2panda_topic(&topic_id), StreamFrom::Frontier, None)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let receiving = receive(topic_id, operations, on_operation.clone(), None);
        Ok(OpenTopic {
            publisher,
            on_operation,
            publishing: Mutex::default(),
            ephemeral,
            tasks: vec![receiving, listening],
        })
    }

    /// What takes in operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.publisher.clone()
    }

    /// Publishes the message as this device's author and deals with it
    /// before returning, so whoever reads right after sees it. Gives the
    /// header it was signed with.
    pub(crate) async fn publish(&self, message: M) -> Result<Header, ToolNodeError> {
        let _one_at_a_time = self.publishing.lock().await;
        let processed = self
            .publisher
            .publish(message.clone())
            .await
            .map_err(publish_error)?
            .await
            .map_err(publish_error)?;
        if processed.is_failed() {
            return Err(publish_error("p2panda could not process it"));
        }
        (self.on_operation)(processed.header(), &message)?;
        Ok(processed.header().clone())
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

/// Hands every operation p2panda delivers for the topic to `on_operation`,
/// then tells p2panda it has been dealt with: so it is not replayed at the
/// next start. For a private topic, also shows who is in it as that
/// changes. Until the task it gives is aborted.
pub(crate) fn receive<M: Payload>(
    topic_id: TopicId,
    mut events: impl Stream<Item = StreamEvent<M>> + Unpin + Send + 'static,
    on_operation: OnOperation<M>,
    space: Option<Arc<PrivateSpace<M>>>,
) -> AbortHandle {
    let receiving = tokio::spawn(async move {
        while let Some(event) = events.next().await {
            let operation = match event {
                StreamEvent::Processed { operation, .. } => operation,
                StreamEvent::Space { members, .. } => {
                    // Who is in a space reaches whoever is subscribed to its
                    // topic; it is shown only to those in it.
                    if let Some(space) = &space
                        && space.joined.lock().await.is_some()
                    {
                        space.show_members(members);
                    }
                    continue;
                }
                _ => continue,
            };
            let header = operation.processed().header();
            // Left unacknowledged, so it comes again at the next start.
            if let Err(error) = on_operation(header, operation.message()) {
                let hash = header.hash();
                eprintln!("Could not take in {hash} of {topic_id}: {error}");
                continue;
            }
            if let Err(error) = operation.ack().await {
                eprintln!("Could not acknowledge {}: {error}", header.hash());
            }
        }
    });
    receiving.abort_handle()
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

    pub(crate) async fn take_all(&self) -> Vec<Arc<OpenTopic<M>>> {
        self.0.lock().await.drain().map(|(_, open)| open).collect()
    }
}

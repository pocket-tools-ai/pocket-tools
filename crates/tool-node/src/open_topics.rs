//! The topics this device has open: syncing each, taking in what arrives on
//! it, and publishing to it. Everything a topic runs while it is open is
//! kept in one place, and ends with it.

use std::{
    collections::{HashMap, hash_map::Entry},
    sync::Arc,
};

use futures::Stream;
use p2panda::{
    operation::{Header, Operation},
    spaces::{Space, SpaceSubscription},
    streams::{EphemeralStreamPublisher, StreamEvent, StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use serde_bytes::ByteBuf;
use tokio::{
    sync::{Mutex, broadcast},
    task::AbortHandle,
};
use tokio_stream::StreamExt;
use tool::TopicId;

use crate::{
    Envelope, StoreError, ToolNodeError, ToolStore, Topic,
    blobs::sync::BlobSync,
    envelope::signed_op,
    ephemeral::Ephemeral,
    relay::sync::{RelaySync, RelayedTopic},
    spaces::{PrivateSpace, space_error},
};

pub(crate) struct OpenTopics {
    p2panda: Arc<p2panda::Node>,
    /// p2panda's own store of the tool's logs, as signed.
    logs: SqliteStore,
    store: ToolStore,
    blob_sync: BlobSync,
    relay: Option<RelaySync>,
    ephemeral: Ephemeral,
    members_changed: broadcast::Sender<TopicId>,
    open: Mutex<HashMap<TopicId, OpenTopic>>,
}

struct OpenTopic {
    transport: Transport,
    /// Held while this device publishes in the topic, so its own operations
    /// reach the store in the order of its log.
    publishing: Arc<Mutex<()>>,
    /// What sends the topic's short-lived messages. The versions topic has
    /// none.
    ephemeral: Option<EphemeralStreamPublisher<ByteBuf>>,
    relayed: Option<RelayedTopic>,
    tasks: Vec<AbortHandle>,
}

/// How this device is in a topic: in the open, or as one of the members of
/// a private space.
#[derive(Clone)]
enum Transport {
    Stream(StreamPublisher<Envelope>),
    Space(Arc<PrivateSpace>),
}

fn p2panda_topic(topic_id: &TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}

fn publish_error(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Publish(error.to_string())
}

impl OpenTopics {
    pub(crate) fn new(
        p2panda: Arc<p2panda::Node>,
        logs: SqliteStore,
        store: ToolStore,
        blob_sync: BlobSync,
        relay: Option<RelaySync>,
        ephemeral: Ephemeral,
        members_changed: broadcast::Sender<TopicId>,
    ) -> Self {
        OpenTopics {
            p2panda,
            logs,
            store,
            blob_sync,
            relay,
            ephemeral,
            members_changed,
            open: Mutex::default(),
        }
    }

    /// Starts syncing the topic and taking in what arrives on it. A private
    /// one stays pending until someone in it adds this device. Does nothing
    /// if the topic is already open.
    pub(crate) async fn open(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        // Locked until the topic is among the open ones, so nobody opens it
        // twice.
        let mut open = self.open.lock().await;
        if open.contains_key(&topic.id) {
            return Ok(());
        }
        let opened = if self.store.operations.is_private(&topic.topic_type)? {
            self.wait_to_join(topic).await?
        } else {
            self.open_stream(topic.id, Some(topic)).await?
        };
        open.insert(topic.id, opened);
        Ok(())
    }

    /// Opens the topic where the tool's author publishes its versions, open
    /// to whoever has the tool.
    pub(crate) async fn open_versions(&self) -> Result<(), ToolNodeError> {
        let mut open = self.open.lock().await;
        let topic_id = self.store.versions_topic_id();
        if let Entry::Vacant(closed) = open.entry(topic_id) {
            closed.insert(self.open_stream(topic_id, None).await?);
        }
        Ok(())
    }

    async fn open_stream(
        &self,
        topic_id: TopicId,
        tools_own: Option<&Topic>,
    ) -> Result<OpenTopic, ToolNodeError> {
        let (publisher, operations) = self
            .p2panda
            .stream_from::<Envelope>(p2panda_topic(&topic_id), StreamFrom::Frontier, None)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let transport = Transport::Stream(publisher.clone());
        self.run(
            topic_id,
            tools_own,
            transport,
            publisher,
            operations,
            None,
            Vec::new(),
        )
        .await
    }

    /// Opens a private topic this device has just created.
    pub(crate) async fn open_created(
        &self,
        topic: &Topic,
        created: Space<Envelope>,
        operations: SpaceSubscription<Envelope>,
    ) -> Result<(), ToolNodeError> {
        let mut open = self.open.lock().await;
        let space = Arc::new(PrivateSpace::new(topic.id, self.members_changed.clone()));
        let importer = created.publisher().clone();
        *space.joined.lock().await = Some(created);
        space.refresh_members().await;
        let transport = Transport::Space(space.clone());
        let opened = self
            .run(
                topic.id,
                Some(topic),
                transport,
                importer,
                operations,
                Some(space),
                Vec::new(),
            )
            .await?;
        open.insert(topic.id, opened);
        Ok(())
    }

    /// Opens a private topic someone shared, which this device waits to be
    /// let into.
    async fn wait_to_join(&self, topic: &Topic) -> Result<OpenTopic, ToolNodeError> {
        let (pending, operations) = self
            .p2panda
            .space_from::<Envelope>(*topic.id.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(space_error)?;
        let space = Arc::new(PrivateSpace::new(topic.id, self.members_changed.clone()));
        let importer = pending.publisher().clone();
        let joining = space.clone();
        let joined = tokio::spawn(async move {
            match pending.joined().await {
                Ok(joined) => {
                    *joining.joined.lock().await = Some(joined);
                    joining.refresh_members().await;
                }
                Err(error) => eprintln!("Could not join a private topic: {error}"),
            }
        });
        let transport = Transport::Space(space.clone());
        let tasks = vec![joined.abort_handle()];
        self.run(
            topic.id,
            Some(topic),
            transport,
            importer,
            operations,
            Some(space),
            tasks,
        )
        .await
    }

    /// Starts everything an open topic runs: taking in its operations, the
    /// short-lived messages of one of the tool's own, and keeping it in step
    /// with the relay. What the relay has goes in through `importer`.
    #[allow(clippy::too_many_arguments)]
    async fn run(
        &self,
        topic_id: TopicId,
        tools_own: Option<&Topic>,
        transport: Transport,
        importer: StreamPublisher<Envelope>,
        operations: impl Stream<Item = StreamEvent<Envelope>> + Unpin + Send + 'static,
        space: Option<Arc<PrivateSpace>>,
        mut tasks: Vec<AbortHandle>,
    ) -> Result<OpenTopic, ToolNodeError> {
        let mut ephemeral = None;
        if let Some(topic) = tools_own {
            let (publisher, listening) = self
                .ephemeral
                .listen(&self.p2panda, topic, space.clone())
                .await?;
            ephemeral = Some(publisher);
            tasks.push(listening);
        }
        let receiving = tokio::spawn(receive_operations(
            self.store.clone(),
            self.blob_sync.clone(),
            topic_id,
            operations,
            space,
        ));
        tasks.push(receiving.abort_handle());
        let relayed = self
            .relay
            .as_ref()
            .map(|relay| relay.start(p2panda_topic(&topic_id), importer));
        Ok(OpenTopic {
            transport,
            publishing: Arc::default(),
            ephemeral,
            relayed,
            tasks,
        })
    }

    /// Publishes the operation as this device's author and takes it in, so
    /// whoever reads right after this returns sees it. Gives its hash.
    /// Fails if the topic is not open.
    pub(crate) async fn publish(
        &self,
        topic_id: &TopicId,
        envelope: Envelope,
    ) -> Result<String, ToolNodeError> {
        let (transport, publishing) = {
            let open = self.open.lock().await;
            let topic = open
                .get(topic_id)
                .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
            (topic.transport.clone(), topic.publishing.clone())
        };
        let _one_at_a_time = publishing.lock().await;
        let header = match &transport {
            Transport::Stream(publisher) => {
                let processed = publisher
                    .publish(envelope.clone())
                    .await
                    .map_err(publish_error)?
                    .await
                    .map_err(publish_error)?;
                if processed.is_failed() {
                    return Err(publish_error("p2panda could not process it"));
                }
                processed.header().clone()
            }
            Transport::Space(space) => {
                let hash = {
                    let joined = space.joined().await?;
                    let published = joined
                        .publish(envelope.clone())
                        .await
                        .map_err(publish_error)?;
                    let hash = published.hash();
                    published.await.map_err(publish_error)?;
                    hash
                };
                // A space says only the hash of what it published: the
                // header is read from where p2panda keeps it.
                self.signed_header(&hash).await?
            }
        };
        let named = envelope.blobs.clone();
        let (seq, op) = signed_op(&header, envelope);
        self.store.receive(topic_id, seq, &op)?;
        let names_bundles = *topic_id == self.store.versions_topic_id();
        self.blob_sync
            .keep_named(&op.hash, names_bundles, &named)
            .await;
        self.nudge_relay(Some(topic_id)).await;
        Ok(op.hash)
    }

    async fn signed_header(&self, hash: &p2panda::Hash) -> Result<Header, ToolNodeError> {
        let operation: Option<Operation> =
            self.logs.get_operation(hash).await.map_err(publish_error)?;
        operation
            .map(|operation| operation.header)
            .ok_or_else(|| publish_error("p2panda did not keep it"))
    }

    /// Sends a short-lived message to whoever has the topic open.
    pub(crate) async fn send_ephemeral(
        &self,
        topic_id: &TopicId,
        body: Vec<u8>,
    ) -> Result<(), ToolNodeError> {
        let open = self.open.lock().await;
        let topic = open
            .get(topic_id)
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        topic
            .ephemeral
            .as_ref()
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?
            .publish(ByteBuf::from(body))
            .await
            .map_err(publish_error)
    }

    /// The space of an open private topic; `None` for one in the open.
    pub(crate) async fn space(
        &self,
        topic_id: &TopicId,
    ) -> Result<Option<Arc<PrivateSpace>>, ToolNodeError> {
        match self.open.lock().await.get(topic_id) {
            Some(OpenTopic {
                transport: Transport::Space(space),
                ..
            }) => Ok(Some(space.clone())),
            Some(_) => Ok(None),
            None => Err(StoreError::UnknownTopic(topic_id.to_string()).into()),
        }
    }

    /// Syncs the topic, or every topic, with the relay without waiting for
    /// the next round.
    pub(crate) async fn nudge_relay(&self, topic_id: Option<&TopicId>) {
        for (open_id, topic) in self.open.lock().await.iter() {
            if topic_id.is_none_or(|topic_id| topic_id == open_id)
                && let Some(relayed) = &topic.relayed
            {
                relayed.wake.notify_one();
            }
        }
    }

    /// Whether the relay holds everything `author` wrote in every open
    /// topic.
    pub(crate) async fn relay_holds_all_of(
        &self,
        author: p2panda::VerifyingKey,
    ) -> Result<bool, ToolNodeError> {
        for (topic_id, topic) in self.open.lock().await.iter() {
            let Some(relayed) = &topic.relayed else {
                return Ok(false);
            };
            if !relayed
                .holds_all_of(&self.logs, &p2panda_topic(topic_id), author)
                .await?
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Stops syncing and taking in every topic.
    pub(crate) async fn close(&self) {
        for (_, topic) in self.open.lock().await.drain() {
            for task in topic.tasks {
                task.abort();
            }
            if let Some(relayed) = topic.relayed {
                relayed.task.abort();
            }
            match topic.transport {
                Transport::Stream(publisher) => {
                    let _ = publisher.close().await;
                }
                Transport::Space(space) => {
                    if let Some(joined) = space.joined.lock().await.take() {
                        let _ = joined.close().await;
                    }
                }
            }
        }
    }
}

/// Hands every operation p2panda delivers for the topic to the store, which
/// validates it, then tells p2panda it has been dealt with: so it is not
/// replayed at the next start. For a private topic, also shows who is in it
/// as that changes.
async fn receive_operations(
    store: ToolStore,
    blob_sync: BlobSync,
    topic_id: TopicId,
    mut events: impl Stream<Item = StreamEvent<Envelope>> + Unpin,
    space: Option<Arc<PrivateSpace>>,
) {
    while let Some(event) = events.next().await {
        let operation = match event {
            StreamEvent::Processed { operation, .. } => operation,
            StreamEvent::Space { members, .. } => {
                // Who is in a space reaches whoever is subscribed to its topic; it is
                // shown only to those in it.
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
        let (seq, op) = signed_op(header, operation.message().clone());
        // Left unacknowledged, so it comes again at the next start.
        if let Err(error) = store.receive(&topic_id, seq, &op) {
            eprintln!("Could not take in {} of {topic_id}: {error}", op.hash);
            continue;
        }
        blob_sync.received(topic_id, &op);
        if let Err(error) = operation.ack().await {
            eprintln!("Could not acknowledge {}: {error}", op.hash);
        }
    }
}

//! Private topics that this device syncs, whatever they carry: only what
//! p2panda does with them. What their operations mean is up to whoever opens
//! them.

use std::{collections::HashMap, sync::Arc};

use p2panda::{
    operation::{Header, Operation},
    spaces::SpaceSubscription,
    streams::{StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use serde_bytes::ByteBuf;
use tokio::{
    sync::{Mutex, broadcast},
    task::AbortHandle,
};
use tool::TopicId;

use super::{PrivateSpace, space_error};
use crate::{
    ToolNodeError,
    envelope::publish_error,
    open_topic::{EphemeralPublisher, EphemeralSubscription, Payload, ephemeral_stream},
};

/// A private topic, synced while this is kept. This device publishes to it
/// once it is among its members.
pub(crate) struct OpenSpace<M: Payload> {
    pub space: Arc<PrivateSpace<M>>,
    /// Held by whoever publishes in the topic until what it published is
    /// dealt with, so this device's own operations are in the order of its
    /// log.
    pub publishing: Mutex<()>,
    importer: StreamPublisher<M>,
    /// p2panda's own store of the logs, as signed.
    logs: SqliteStore,
    ephemeral: EphemeralPublisher,
    /// Waiting to be let in, until this device is, and what whoever opened
    /// the topic runs on it, for as long as it is open.
    tasks: Vec<AbortHandle>,
}

impl<M: Payload> OpenSpace<M> {
    /// Starts a private topic, with this device as its first member. Gives
    /// its operations and its short-lived messages as they arrive, for
    /// whoever opened it to deal with.
    pub(crate) async fn create(
        p2panda: &p2panda::Node,
        logs: SqliteStore,
        members_changed: broadcast::Sender<TopicId>,
    ) -> Result<(Self, SpaceSubscription<M>, EphemeralSubscription), ToolNodeError> {
        let (created, operations) = p2panda.create_space::<M>().await.map_err(space_error)?;
        let topic_id = TopicId::from(*created.id().as_bytes());
        let space = Arc::new(PrivateSpace::new(topic_id, members_changed));
        let (ephemeral, ephemeral_messages) = ephemeral_stream(p2panda, &space.topic).await?;
        let importer = created.publisher().clone();
        *space.joined.lock().await = Some(created);
        space.refresh_members().await;
        let open = OpenSpace {
            space,
            publishing: Mutex::default(),
            importer,
            logs,
            ephemeral,
            tasks: Vec::new(),
        };
        Ok((open, operations, ephemeral_messages))
    }

    /// Opens a private topic someone shared, which this device waits to be
    /// let into. Gives its operations and its short-lived messages as they
    /// arrive, for whoever opened it to deal with.
    pub(crate) async fn wait_to_join(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
        logs: SqliteStore,
        members_changed: broadcast::Sender<TopicId>,
    ) -> Result<(Self, SpaceSubscription<M>, EphemeralSubscription), ToolNodeError> {
        let space = Arc::new(PrivateSpace::new(topic_id, members_changed));
        let (ephemeral, ephemeral_messages) = ephemeral_stream(p2panda, &topic_id).await?;
        let (pending, operations) = p2panda
            .space_from::<M>(*space.topic.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(space_error)?;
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
        let open = OpenSpace {
            space,
            publishing: Mutex::default(),
            importer,
            logs,
            ephemeral,
            tasks: vec![joined.abort_handle()],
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
        self.importer.clone()
    }

    /// Signs the message as this device's author, encrypted to the space,
    /// and gives the header it was signed with.
    pub(crate) async fn publish(&self, message: M) -> Result<Header, ToolNodeError> {
        let hash = {
            let joined = self.space.joined().await?;
            let published = joined.publish(message).await.map_err(publish_error)?;
            let hash = published.hash();
            published.await.map_err(publish_error)?;
            hash
        };
        // A space says only the hash of what it published: the header is
        // read from where p2panda keeps it.
        let operation: Option<Operation> = self
            .logs
            .get_operation(&hash)
            .await
            .map_err(publish_error)?;
        operation
            .map(|operation| operation.header)
            .ok_or_else(|| publish_error("p2panda did not keep it"))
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
        if let Some(joined) = self.space.joined.lock().await.take() {
            let _ = joined.close().await;
        }
    }
}

/// The private topics that this device syncs, by their id.
pub(crate) struct OpenSpaces<M: Payload>(Mutex<HashMap<TopicId, Arc<OpenSpace<M>>>>);

impl<M: Payload> Default for OpenSpaces<M> {
    fn default() -> Self {
        OpenSpaces(Mutex::default())
    }
}

impl<M: Payload> OpenSpaces<M> {
    pub(crate) async fn get(&self, topic_id: &TopicId) -> Option<Arc<OpenSpace<M>>> {
        self.0.lock().await.get(topic_id).cloned()
    }

    /// The space, opened with `opening` unless it is open already. Locked
    /// until it is among the open ones, so nobody opens it twice.
    pub(crate) async fn get_or_open(
        &self,
        topic_id: TopicId,
        opening: impl Future<Output = Result<OpenSpace<M>, ToolNodeError>>,
    ) -> Result<Arc<OpenSpace<M>>, ToolNodeError> {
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

    pub(crate) async fn take_all(&self) -> Vec<Arc<OpenSpace<M>>> {
        self.0.lock().await.drain().map(|(_, open)| open).collect()
    }
}

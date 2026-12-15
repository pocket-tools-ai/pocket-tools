//! Private topics that this device syncs, whatever they carry.

use std::{collections::HashMap, sync::Arc};

use p2panda::{
    operation::{Header, Operation},
    spaces::{Space, SpaceSubscription},
    streams::{EphemeralStreamPublisher, StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use serde_bytes::ByteBuf;
use tokio::{sync::Mutex, task::AbortHandle};
use tool::TopicId;

use super::{PrivateSpace, space_error};
use crate::{
    ToolNodeError,
    envelope::publish_error,
    open_topic::{OnOperation, Payload, receive},
};

/// A private topic, synced while this is kept. This device publishes to it
/// once it is among its members.
pub(crate) struct OpenSpace<M: Payload> {
    pub space: Arc<PrivateSpace<M>>,
    importer: StreamPublisher<M>,
    on_operation: OnOperation<M>,
    /// Held while this device publishes, so its own operations are dealt
    /// with in the order of its log.
    publishing: Mutex<()>,
    /// p2panda's own store of the logs, as signed.
    logs: SqliteStore,
    ephemeral: EphemeralStreamPublisher<ByteBuf>,
    /// Receiving its operations, listening to its short-lived messages and,
    /// until this device is let in, waiting for that.
    tasks: Vec<AbortHandle>,
}

impl<M: Payload> OpenSpace<M> {
    /// Opens a private topic this device has just created.
    pub(crate) async fn created(
        space: Arc<PrivateSpace<M>>,
        created: Space<M>,
        operations: SpaceSubscription<M>,
        on_operation: OnOperation<M>,
        logs: SqliteStore,
        ephemeral: EphemeralStreamPublisher<ByteBuf>,
        listening: AbortHandle,
    ) -> Self {
        let importer = created.publisher().clone();
        *space.joined.lock().await = Some(created);
        space.refresh_members().await;
        let receiving = receive(
            space.topic,
            operations,
            on_operation.clone(),
            Some(space.clone()),
        );
        OpenSpace {
            space,
            importer,
            on_operation,
            publishing: Mutex::default(),
            logs,
            ephemeral,
            tasks: vec![receiving, listening],
        }
    }

    /// Opens a private topic someone shared, which this device waits to be
    /// let into.
    pub(crate) async fn wait_to_join(
        p2panda: &p2panda::Node,
        space: Arc<PrivateSpace<M>>,
        on_operation: OnOperation<M>,
        logs: SqliteStore,
        ephemeral: EphemeralStreamPublisher<ByteBuf>,
        listening: AbortHandle,
    ) -> Result<Self, ToolNodeError> {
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
        let receiving = receive(
            space.topic,
            operations,
            on_operation.clone(),
            Some(space.clone()),
        );
        Ok(OpenSpace {
            space,
            importer,
            on_operation,
            publishing: Mutex::default(),
            logs,
            ephemeral,
            tasks: vec![receiving, listening, joined.abort_handle()],
        })
    }

    /// What takes in operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.importer.clone()
    }

    /// Publishes the message as this device's author, encrypted to the
    /// space, and deals with it before returning. Gives the header it was
    /// signed with.
    pub(crate) async fn publish(&self, message: M) -> Result<Header, ToolNodeError> {
        let _one_at_a_time = self.publishing.lock().await;
        let hash = {
            let joined = self.space.joined().await?;
            let published = joined
                .publish(message.clone())
                .await
                .map_err(publish_error)?;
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
        let header = operation
            .map(|operation| operation.header)
            .ok_or_else(|| publish_error("p2panda did not keep it"))?;
        (self.on_operation)(&header, &message)?;
        Ok(header)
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

    pub(crate) async fn take_all(&self) -> Vec<Arc<OpenSpace<M>>> {
        self.0.lock().await.drain().map(|(_, open)| open).collect()
    }
}

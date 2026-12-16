//! Private topics that this device syncs, whatever they carry: only what
//! p2panda does with them. What their operations mean is up to whoever opens
//! them.

use std::sync::Arc;

use p2panda::{
    operation::Operation,
    spaces::SpaceSubscription,
    streams::{StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use tokio::sync::Mutex;
use tool::TopicId;

use super::PrivateSpace;
use crate::{
    ToolNodeError,
    open_topic::{
        EphemeralPublisher, EphemeralSubscription, Payload, Published, Task, ephemeral_stream,
        send_ephemeral, spawn,
    },
};

/// A private topic, synced while this is kept. This device publishes to it
/// once it is among its members.
pub(crate) struct OpenSpace<M: Payload> {
    pub space: Arc<PrivateSpace<M>>,
    publishing: Mutex<()>,
    importer: StreamPublisher<M>,
    /// p2panda's own store of the logs, as signed.
    logs: SqliteStore,
    ephemeral: EphemeralPublisher,
    /// Waiting to be let in, until this device is, and what whoever opened
    /// the topic runs on it.
    tasks: Vec<Task>,
}

impl<M: Payload> OpenSpace<M> {
    /// Starts a private topic, with this device as its first member. Gives
    /// its operations and its short-lived messages as they arrive, for
    /// whoever opened it to deal with.
    pub(crate) async fn create(
        p2panda: &p2panda::Node,
        logs: SqliteStore,
    ) -> Result<(Self, SpaceSubscription<M>, EphemeralSubscription), ToolNodeError> {
        let (created, operations) = p2panda
            .create_space::<M>()
            .await
            .map_err(ToolNodeError::space)?;
        let topic_id = TopicId::from(*created.id().as_bytes());
        let space = Arc::new(PrivateSpace::new(topic_id));
        let (ephemeral, ephemeral_messages) = ephemeral_stream(p2panda, &space.topic).await?;
        let importer = created.publisher().clone();
        space.let_in(created).await;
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
    ) -> Result<(Self, SpaceSubscription<M>, EphemeralSubscription), ToolNodeError> {
        let space = Arc::new(PrivateSpace::new(topic_id));
        let (ephemeral, ephemeral_messages) = ephemeral_stream(p2panda, &topic_id).await?;
        let (pending, operations) = p2panda
            .space_from::<M>(*space.topic.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::space)?;
        let importer = pending.publisher().clone();
        let joining = space.clone();
        let joined = spawn(async move {
            match pending.joined().await {
                Ok(joined) => joining.let_in(joined).await,
                Err(error) => {
                    log::warn!("Could not join a private topic: {error}");
                    joining.could_not_join();
                }
            }
        });
        let open = OpenSpace {
            space,
            publishing: Mutex::default(),
            importer,
            logs,
            ephemeral,
            tasks: vec![joined],
        };
        Ok((open, operations, ephemeral_messages))
    }

    /// From now on the task runs until the topic is let go of.
    pub(crate) fn attach(&mut self, task: Task) {
        self.tasks.push(task);
    }

    /// What takes in operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.importer.clone()
    }

    /// Signs the message as this device's author, encrypted to the space.
    pub(crate) async fn publish(&self, message: M) -> Result<Published<'_>, ToolNodeError> {
        let in_log_order = self.publishing.lock().await;
        let hash = {
            let joined = self.space.joined()?;
            let published = joined
                .publish(message)
                .await
                .map_err(ToolNodeError::publish)?;
            let hash = published.hash();
            published.await.map_err(ToolNodeError::publish)?;
            hash
        };
        // A space says only the hash of what it published: the header is
        // read from where p2panda keeps it.
        let operation: Option<Operation> = self
            .logs
            .get_operation(&hash)
            .await
            .map_err(ToolNodeError::publish)?;
        let operation = operation.ok_or(ToolNodeError::NotKept)?;
        Ok(Published {
            header: operation.header,
            in_log_order,
        })
    }

    pub(crate) async fn send_ephemeral(&self, body: Vec<u8>) -> Result<(), ToolNodeError> {
        send_ephemeral(&self.ephemeral, body).await
    }

    /// Ends p2panda's sync of the space, whether this device is in it or
    /// not, so it can be opened again at once.
    pub(crate) async fn close(&self) {
        let _ = self.importer.close().await;
    }
}

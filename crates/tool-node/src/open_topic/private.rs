use std::sync::Arc;

use p2panda::{
    operation::Operation,
    spaces::SpaceSubscription,
    streams::{StreamFrom, StreamPublisher},
};
use p2panda_store::{SqliteStore, operations::OperationStore};
use tokio::sync::Mutex;
use tool::TopicId;

use super::{Membership, Published, Task, spawn};
use crate::{Envelope, ToolNodeError};

/// p2panda calls a private topic a space.
pub(crate) struct SyncingPrivateTopic {
    pub(crate) membership: Arc<Membership>,
    publishing: Mutex<()>,
    importer: StreamPublisher<Envelope>,
    /// p2panda's own store of the logs, as signed.
    logs: SqliteStore,
    _joining: Option<Task>,
}

impl SyncingPrivateTopic {
    /// p2panda gives the new topic its id.
    pub(crate) async fn create(
        p2panda: &p2panda::Node,
        logs: SqliteStore,
    ) -> Result<(TopicId, Self, SpaceSubscription<Envelope>), ToolNodeError> {
        let (created, operations) = p2panda
            .create_space::<Envelope>()
            .await
            .map_err(ToolNodeError::space)?;
        let topic_id = TopicId::from(*created.id().as_bytes());
        let importer = created.publisher().clone();
        let membership = Arc::new(Membership::default());
        membership.set_joined(created).await;
        let syncing = SyncingPrivateTopic {
            membership,
            publishing: Mutex::default(),
            importer,
            logs,
            _joining: None,
        };
        Ok((topic_id, syncing, operations))
    }

    /// Of a topic someone shared: this device waits for someone in it to add
    /// it.
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
        logs: SqliteStore,
    ) -> Result<(Self, SpaceSubscription<Envelope>), ToolNodeError> {
        let (pending, operations) = p2panda
            .space_from::<Envelope>(*topic_id.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::space)?;
        let importer = pending.publisher().clone();
        let membership = Arc::new(Membership::default());
        let joining = membership.clone();
        let joining = spawn(async move {
            match pending.joined().await {
                Ok(space) => joining.set_joined(space).await,
                Err(error) => {
                    log::warn!("Could not join a private topic: {error}");
                    joining.give_up_joining();
                }
            }
        });
        let syncing = SyncingPrivateTopic {
            membership,
            publishing: Mutex::default(),
            importer,
            logs,
            _joining: Some(joining),
        };
        Ok((syncing, operations))
    }

    pub(crate) fn importer(&self) -> StreamPublisher<Envelope> {
        self.importer.clone()
    }

    /// Encrypted to the topic's members.
    pub(crate) async fn publish(&self, message: Envelope) -> Result<Published<'_>, ToolNodeError> {
        let publishing_lock = self.publishing.lock().await;
        let published = self
            .membership
            .joined_space()?
            .publish(message)
            .await
            .map_err(ToolNodeError::publish)?;
        let hash = published.hash();
        published.await.map_err(ToolNodeError::publish)?;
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
            publishing_lock,
        })
    }

    pub(crate) async fn close(&self) {
        let _ = self.importer.close().await;
    }
}

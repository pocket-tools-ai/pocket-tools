use p2panda::streams::{StreamFrom, StreamPublisher, StreamSubscription};
use tokio::sync::Mutex;
use tool::TopicId;

use super::{Payload, Published};
use crate::{ToolNodeError, p2panda_ids::p2panda_topic};

pub(crate) struct SyncingPublicTopic<M> {
    publisher: StreamPublisher<M>,
    publishing: Mutex<()>,
}

impl<M: Payload> SyncingPublicTopic<M> {
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        topic_id: TopicId,
    ) -> Result<(Self, StreamSubscription<M>), ToolNodeError> {
        let (publisher, operations) = p2panda
            .stream_from::<M>(p2panda_topic(&topic_id), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::spawn)?;
        let syncing = SyncingPublicTopic {
            publisher,
            publishing: Mutex::default(),
        };
        Ok((syncing, operations))
    }

    /// What ingests operations of the topic that came some other way than
    /// p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<M> {
        self.publisher.clone()
    }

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

    pub(crate) async fn close(&self) {
        let _ = self.publisher.close().await;
    }
}

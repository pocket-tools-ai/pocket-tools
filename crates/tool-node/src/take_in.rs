//! How every operation reaches the tool's store, whichever topic it is of:
//! the ones p2panda delivers, and the ones this device publishes.

use futures_core::Stream;
use p2panda::{operation::Header, streams::StreamEvent};
use tokio::task::AbortHandle;
use tokio_stream::StreamExt;
use tool::{OpHash, TopicId};
use tool_store::{StoreError, ToolStore};

use crate::{
    ToolNodeError,
    open_topic::{Payload, Published},
    p2panda_ids::op_hash,
    relay::NodeRelay,
};

pub(crate) trait TakenIn: Payload {
    /// The same operation can come more than once: when it is published and
    /// again when it comes back through the topic, and again after a crash.
    /// A second time changes nothing.
    fn take_in(
        &self,
        store: &ToolStore,
        topic_id: &TopicId,
        signed_with: &Header,
    ) -> Result<(), StoreError>;
}

/// Until the task it gives is aborted.
pub(crate) fn take_in_what_arrives<M: TakenIn>(
    store: ToolStore,
    topic_id: TopicId,
    mut events: impl Stream<Item = StreamEvent<M>> + Send + Unpin + 'static,
) -> AbortHandle {
    let taking_in = tokio::spawn(async move {
        while let Some(event) = events.next().await {
            let StreamEvent::Processed { operation, .. } = event else {
                continue;
            };
            let header = operation.processed().header();
            // Left unacknowledged, so it comes again at the next start.
            if let Err(error) = operation.message().take_in(&store, &topic_id, header) {
                let hash = header.hash();
                log::warn!("Could not take in {hash} of {topic_id}: {error}");
                continue;
            }
            // Only now, so it is not replayed at the next start.
            if let Err(error) = operation.ack().await {
                log::warn!("Could not acknowledge {}: {error}", header.hash());
            }
        }
    });
    taking_in.abort_handle()
}

/// Resolves once what was published has been taken in here, so whoever
/// reads right after sees it.
pub(crate) async fn publish_and_take_in<M: TakenIn>(
    store: &ToolStore,
    relay: &NodeRelay,
    topic_id: &TopicId,
    message: &M,
    publishing: impl Future<Output = Result<Published<'_>, ToolNodeError>>,
) -> Result<OpHash, ToolNodeError> {
    let published = publishing.await?;
    message.take_in(store, topic_id, &published.header)?;
    drop(published.in_log_order);
    relay.nudge();
    Ok(op_hash(&published.header))
}

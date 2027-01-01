use futures_core::Stream;
use p2panda::{
    operation::{ExtensionsVariantV1, Header, LogId, SpacesHeaderArgs},
    streams::{ProcessedOperation, StreamEvent},
};
use tokio_stream::StreamExt;
use tool::{OpHash, TopicId};
use tool_store::{StoreError, ToolStore};

use crate::{
    ToolNodeError,
    open_topic::{Payload, Published, Task, spawn},
    p2panda_ids::{op_hash, p2panda_topic},
};

// The same operation can come more than once: published and then back through
// the topic, or again after a crash. The second time must change nothing.
pub(crate) type IngestOperation<M> =
    fn(&ToolStore, &TopicId, &M, &Header) -> Result<(), StoreError>;

/// p2panda takes whatever it is handed into the topic it is handed in, so a peer
/// or the relay could replay one topic's operations in another.
pub(crate) fn was_written_in(header: &Header, topic: &TopicId) -> bool {
    match &header.extensions.variant {
        ExtensionsVariantV1::Basic(basic) => {
            basic.log_id == LogId::from_topic(p2panda_topic(topic))
        }
        ExtensionsVariantV1::Space(space) => match &space.args {
            SpacesHeaderArgs::KeyAgreement { space_id, .. }
            | SpacesHeaderArgs::SpaceUpdate { space_id, .. }
            | SpacesHeaderArgs::Application { space_id, .. } => {
                space_id.as_bytes() == topic.as_bytes()
            }
            // Key bundles and groups are of no one space.
            SpacesHeaderArgs::Member | SpacesHeaderArgs::Group { .. } => true,
        },
    }
}

pub(crate) fn ingest_arriving_operations<M: Payload>(
    store: ToolStore,
    topic_id: TopicId,
    mut events: impl Stream<Item = StreamEvent<M>> + Send + Unpin + 'static,
    ingest: IngestOperation<M>,
) -> Task {
    spawn(async move {
        while let Some(event) = events.next().await {
            let StreamEvent::Processed { operation, .. } = event else {
                continue;
            };
            ingest_and_acknowledge(&store, &topic_id, &operation, ingest).await;
        }
    })
}

pub(crate) async fn ingest_and_acknowledge<M: Payload>(
    store: &ToolStore,
    topic_id: &TopicId,
    operation: &ProcessedOperation<M>,
    ingest: IngestOperation<M>,
) {
    let header = operation.processed().header();
    if !was_written_in(header, topic_id) {
        // Acknowledged below, so it does not come again.
        log::warn!(
            "Refused {} in {topic_id}: it was written in another topic",
            header.hash()
        );
    } else if let Err(error) = ingest(store, topic_id, operation.message(), header) {
        // Left unacknowledged, so it comes again at the next start.
        let hash = header.hash();
        log::warn!("Could not ingest {hash} of {topic_id}: {error}");
        return;
    }
    if let Err(error) = operation.ack().await {
        log::warn!("Could not acknowledge {}: {error}", header.hash());
    }
}

pub(crate) async fn publish_and_ingest<M: Payload>(
    store: &ToolStore,
    topic_id: &TopicId,
    message: &M,
    ingest: IngestOperation<M>,
    publishing: impl Future<Output = Result<Published<'_>, ToolNodeError>>,
) -> Result<OpHash, ToolNodeError> {
    let published = publishing.await?;
    ingest(store, topic_id, message, &published.header)?;
    drop(published.publishing_lock);
    Ok(op_hash(&published.header))
}

#[cfg(test)]
mod tests {
    use p2panda::{
        SigningKey,
        operation::{Extensions, Header},
    };

    use super::*;

    #[test]
    fn an_operation_is_written_only_in_the_topic_its_log_is_of() {
        let (items, secrets) = (TopicId::from([1; 32]), TopicId::from([2; 32]));
        let header = Header::builder().build(
            &SigningKey::generate(),
            Extensions::from_topic(p2panda_topic(&items)),
        );
        assert!(was_written_in(&header, &items));
        assert!(!was_written_in(&header, &secrets));
    }
}

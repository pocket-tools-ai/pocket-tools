//! The node's side of a tool's versions: the topic where its author
//! publishes them, publishing in it, and moving along them.

mod publishing;
mod updates;

pub use updates::{Update, published_by_its_author};

use std::sync::Arc;

use p2panda::{
    operation::Header,
    streams::{StreamEvent, StreamPublisher, StreamSubscription},
};
use tokio::{sync::broadcast, task::AbortHandle};
use tokio_stream::StreamExt;
use tool::{Op, VERSIONS_TOPIC_TYPE};

use crate::{
    Blobs, ChangeRequest, StoreError, ToolNodeError, ToolStore, Topic, Version, VersionOp,
    VersionsEvent, ephemeral::Ephemeral, open_topic::OpenTopic, peers::Peers, relay::NodeRelay,
};

/// The topic where the tool's author publishes its versions, and anyone
/// asks them for changes, with what this device has of it.
pub struct VersionsTopic {
    topic: OpenTopic<VersionOp>,
    store: ToolStore,
    blobs: Blobs,
    relay: NodeRelay,
    me: String,
}

impl VersionsTopic {
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        store: &ToolStore,
        blobs: &Blobs,
        relay: &NodeRelay,
        peers: &Option<Arc<Peers>>,
        ephemeral: &Ephemeral,
        me: &str,
    ) -> Result<Self, ToolNodeError> {
        let (store, blobs, relay) = (store.clone(), blobs.clone(), relay.clone());
        let topic_id = store.versions_topic_id();
        let (mut topic, operations, ephemeral_messages) =
            OpenTopic::open(p2panda, topic_id).await?;
        topic.attach(receive(store.clone(), peers.clone(), operations));
        // No short-lived message is of the versions topic's type, so none
        // is ever accepted there.
        let without_message_types = Topic {
            id: topic_id,
            topic_type: VERSIONS_TOPIC_TYPE.to_string(),
            key: String::new(),
        };
        topic.attach(ephemeral.listen(without_message_types, None, ephemeral_messages));
        Ok(VersionsTopic {
            topic,
            store,
            blobs,
            relay,
            me: me.to_string(),
        })
    }

    /// Every version the author published that this device has, oldest
    /// first.
    pub fn list_versions(&self) -> Result<Vec<Version>, StoreError> {
        self.store.versions.published()
    }

    /// Every change request, each as the author answered it, oldest first.
    pub fn list_change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        self.store.versions.change_requests()
    }

    /// Each version, change request and decline that becomes valid from now
    /// on. What is there already is read with `list_versions` and
    /// `list_change_requests`.
    pub fn events(&self) -> broadcast::Receiver<VersionsEvent> {
        self.store.versions.events()
    }

    /// Whether this device can write in the tool's own topics: the author
    /// has published a version with the rules of the bundle it runs, which
    /// is what it writes under. Not until the author's versions arrive, and
    /// never if the author didn't publish these rules.
    pub fn can_write(&self) -> Result<bool, StoreError> {
        self.store.versions.can_write()
    }

    /// What takes in operations of the versions topic that came some other
    /// way than p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<VersionOp> {
        self.topic.importer()
    }

    pub(crate) async fn close(&self) {
        self.topic.close().await;
    }
}

/// The store takes in and validates an operation of the versions topic,
/// whoever wrote it. A second time changes nothing.
fn take_in(
    store: &ToolStore,
    header: &Header,
    version_op: &VersionOp,
) -> Result<(), ToolNodeError> {
    let topic_id = store.versions_topic_id();
    let op = Op {
        hash: header.hash().to_hex(),
        author: header.verifying_key.to_hex(),
        timestamp: header.extensions.timestamp().into(),
        op_type: version_op.op_type().to_string(),
        payload: version_op.payload(),
        deps: Vec::new(),
        blobs: version_op.blobs(),
        rules: String::new(),
    };
    store.receive(&topic_id, u64::from(header.seq_num), &op)?;
    Ok(())
}

/// Takes in every operation p2panda delivers for the versions topic, then
/// tells p2panda it has been dealt with, so it is not replayed at the next
/// start. Until the task it gives is aborted.
fn receive(
    store: ToolStore,
    peers: Option<Arc<Peers>>,
    mut operations: StreamSubscription<VersionOp>,
) -> AbortHandle {
    let receiving = tokio::spawn(async move {
        while let Some(event) = operations.next().await {
            let StreamEvent::Processed { operation, .. } = event else {
                continue;
            };
            let header = operation.processed().header();
            // Left unacknowledged, so it comes again at the next start.
            if let Err(error) = take_in(&store, header, operation.message()) {
                let (hash, topic_id) = (header.hash(), store.versions_topic_id());
                eprintln!("Could not take in {hash} of {topic_id}: {error}");
                continue;
            }
            // Whoever wrote in the tool may be online now.
            if let Some(peers) = &peers {
                peers.meet(header.verifying_key).await;
            }
            if let Err(error) = operation.ack().await {
                eprintln!("Could not acknowledge {}: {error}", header.hash());
            }
        }
    });
    receiving.abort_handle()
}

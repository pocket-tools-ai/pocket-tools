//! The node's side of a tool's versions: the topic where its author
//! publishes them, publishing in it, and moving along them.

mod publishing;
mod updates;

pub use updates::{Update, published_by_its_author};

use p2panda::{operation::Header, streams::StreamPublisher};
use tool::{Author, TopicId};
use tool_store::{ChangeRequest, ReceivedVersionOp, StoreError, ToolStore, Version, VersionOp};

use crate::{
    Blobs, ToolNodeError,
    open_topic::OpenTopic,
    p2panda_ids::{author, op_hash},
    relay::NodeRelay,
    take_in::take_in_what_arrives,
};

/// The topic where the tool's author publishes its versions, and anyone
/// asks them for changes, with what this device has of it.
pub struct VersionsTopic {
    topic: OpenTopic<VersionOp>,
    store: ToolStore,
    blobs: Blobs,
    relay: NodeRelay,
    me: Author,
}

impl VersionsTopic {
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        store: &ToolStore,
        blobs: &Blobs,
        relay: &NodeRelay,
        me: Author,
    ) -> Result<Self, ToolNodeError> {
        let (store, blobs, relay) = (store.clone(), blobs.clone(), relay.clone());
        let topic_id = store.versions_topic_id();
        let (mut topic, operations) = OpenTopic::open(p2panda, topic_id).await?;
        topic.attach(take_in_what_arrives(
            store.clone(),
            topic_id,
            operations,
            take_in_version,
        ));
        Ok(VersionsTopic {
            topic,
            store,
            blobs,
            relay,
            me,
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

fn take_in_version(
    store: &ToolStore,
    // Every one of them is of the tool's one versions topic.
    _: &TopicId,
    version_op: &VersionOp,
    signed_with: &Header,
) -> Result<(), StoreError> {
    store.receive_version(&ReceivedVersionOp {
        hash: op_hash(signed_with),
        author: author(&signed_with.verifying_key),
        seq: u64::from(signed_with.seq_num),
        timestamp: signed_with.extensions.timestamp().into(),
        op: version_op.clone(),
    })
}

//! The node's side of a tool's versions: the topic where its author
//! publishes them, publishing in it, and moving along them.

mod publishing;
mod updates;

pub use updates::{Update, published_by_its_author};

use p2panda::{operation::Header, streams::StreamPublisher};
use tokio::sync::broadcast;
use tool::{Author, TopicId, VERSIONS_TOPIC_TYPE};
use tool_store::{
    ChangeRequest, ReceivedVersionOp, StoreError, ToolStore, Topic, Version, VersionOp,
    VersionsEvent,
};

use crate::{
    Blobs, ToolNodeError,
    ephemeral::Ephemeral,
    open_topic::OpenTopic,
    p2panda_ids::{author, op_hash},
    relay::NodeRelay,
    take_in::{TakenIn, take_in_what_arrives},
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
        ephemeral: &Ephemeral,
        me: Author,
    ) -> Result<Self, ToolNodeError> {
        let (store, blobs, relay) = (store.clone(), blobs.clone(), relay.clone());
        let topic_id = store.versions_topic_id();
        let (mut topic, operations, ephemeral_messages) =
            OpenTopic::open(p2panda, topic_id).await?;
        topic.attach(take_in_what_arrives(store.clone(), topic_id, operations));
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

impl TakenIn for VersionOp {
    fn take_in(
        &self,
        store: &ToolStore,
        // Every one of them is of the tool's one versions topic.
        _: &TopicId,
        signed_with: &Header,
    ) -> Result<(), StoreError> {
        store.receive_version(&ReceivedVersionOp {
            hash: op_hash(signed_with),
            author: author(&signed_with.verifying_key),
            seq: u64::from(signed_with.seq_num),
            timestamp: signed_with.extensions.timestamp().into(),
            op: self.clone(),
        })
    }
}

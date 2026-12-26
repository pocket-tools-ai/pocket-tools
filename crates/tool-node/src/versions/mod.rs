//! The node's side of a tool's versions: the topic where its author
//! publishes them, editing the tool, asking for changes and answering them,
//! and moving along the versions.

mod change_request_bundles;
mod editing;
mod known;
mod publishing;
mod refusal;
mod updates;

pub use change_request_bundles::ChangeRequestBundles;
pub use known::{ChangeRequestInfo, KnownVersions};
pub use refusal::VersionRefusal;
pub use updates::{
    NewestVersionCheck, WhyVersionIsRefused, check_author_published_in_temporary_node,
};

use p2panda::{operation::Header, streams::StreamPublisher};
use tool::{Author, Tool, ToolBundle, ToolError, TopicId};
use tool_store::{ChangeRequest, ReceivedVersionOp, StoreError, ToolStore, Version, VersionOp};

use crate::{
    Blobs, ToolNodeError,
    ingest::ingest_arriving_operations,
    open_topic::{SyncingPublicTopic, Task},
    p2panda_ids::{author, op_hash},
};

/// The topic where the tool's author publishes its versions, and anyone
/// asks them for changes, with what this device has of it.
pub struct VersionsTopic {
    topic: SyncingPublicTopic<VersionOp>,
    _ingesting: Task,
    store: ToolStore,
    blobs: Blobs,
    me: Author,
}

impl VersionsTopic {
    pub(crate) async fn open(
        p2panda: &p2panda::Node,
        store: &ToolStore,
        blobs: &Blobs,
        me: Author,
    ) -> Result<Self, ToolNodeError> {
        let (store, blobs) = (store.clone(), blobs.clone());
        let topic_id = store.tool().versions_topic_id();
        let (topic, operations) = SyncingPublicTopic::open(p2panda, topic_id).await?;
        let ingesting =
            ingest_arriving_operations(store.clone(), topic_id, operations, ingest_version);
        Ok(VersionsTopic {
            topic,
            _ingesting: ingesting,
            store,
            blobs,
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

    /// What ingests operations of the versions topic that came some other
    /// way than p2panda's own sync.
    pub(crate) fn importer(&self) -> StreamPublisher<VersionOp> {
        self.topic.importer()
    }

    pub(crate) async fn close(&self) {
        self.topic.close().await;
    }
}

/// Compiling loads each of the tool's scripts: off the async threads.
async fn compile(bundle: ToolBundle) -> Result<Result<Tool, ToolError>, ToolNodeError> {
    tokio::task::spawn_blocking(move || bundle.compile())
        .await
        .map_err(ToolNodeError::blobs)
}

fn ingest_version(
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

mod authors;
mod bundles_to_merge;
mod editing;
mod known;
mod merging;
mod publishing;
mod refusal;
mod updates;

pub use authors::{AuthorInfo, AuthorRequestInfo, MyProfile};
pub use bundles_to_merge::BundlesToMerge;
pub use known::{ChangeRequestInfo, ChangeRequestNews, KnownVersions};
pub use merging::VersionToMerge;
pub use refusal::VersionRefusal;
pub use updates::{
    NewestVersionCheck, PublishedBy, WhyVersionIsRefused, look_at_published_in_temporary_node,
};

use std::sync::Arc;

use p2panda::{
    operation::Header,
    spaces::SpaceSubscription,
    streams::{ProcessedOperation, StreamFrom, StreamPublisher},
};
use p2panda_store::SqliteStore;
use tokio::sync::Mutex;
use tool::{Author, Tool, ToolBundle, ToolError, TopicId};
use tool_store::{
    ChangeRequest, MainHistory, ReceivedVersionOp, StoreError, ToolStore, Version, VersionOp,
};

use crate::{
    Blobs, ToolNodeError,
    open_topic::{CouldWrite, Judge, Task, Verdict, ingest_judged_operations},
    p2panda_ids::{author, op_hash},
};
use authors::AuthorsGroup;

pub struct VersionsTopic {
    p2panda: Arc<p2panda::Node>,
    importer: StreamPublisher<VersionOp>,
    /// Held while publishing, so this device's operations are ingested in the order
    /// of its log.
    publishing: Mutex<()>,
    authors: Arc<AuthorsGroup>,
    changing_authors: Mutex<()>,
    _ingesting: Task,
    store: ToolStore,
    blobs: Blobs,
    me: Author,
}

impl VersionsTopic {
    pub(crate) async fn open(
        p2panda: &Arc<p2panda::Node>,
        signed_logs: &SqliteStore,
        store: &ToolStore,
        blobs: &Blobs,
        me: Author,
    ) -> Result<Self, ToolNodeError> {
        let topic_id = store.tool().versions_topic_id();
        // As a public group does: see `SyncingGroup::open`.
        let (pending, operations): (_, SpaceSubscription<VersionOp>) = p2panda
            .space_from(*topic_id.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(ToolNodeError::spawn)?;
        let importer = pending.publisher().clone();
        let authors = Arc::new(AuthorsGroup::new(p2panda, signed_logs, store, &importer));
        authors.save_authors().await?;
        let judge = VersionsJudge {
            store: store.clone(),
            authors: authors.clone(),
        };
        Ok(VersionsTopic {
            p2panda: p2panda.clone(),
            importer,
            publishing: Mutex::default(),
            authors,
            changing_authors: Mutex::default(),
            _ingesting: ingest_judged_operations(Arc::new(judge), operations),
            store: store.clone(),
            blobs: blobs.clone(),
            me,
        })
    }

    /// With more than one newest while its authors have some to merge.
    pub fn main_history(&self) -> Result<MainHistory, StoreError> {
        self.store.versions.main_history()
    }

    pub fn list_versions(&self) -> Result<Vec<Version>, StoreError> {
        self.store.versions.published()
    }

    pub fn list_change_requests(&self) -> Result<Vec<ChangeRequest>, StoreError> {
        self.store.versions.change_requests()
    }

    pub fn can_write(&self) -> Result<bool, StoreError> {
        self.store.versions.can_write()
    }

    pub(crate) fn importer(&self) -> StreamPublisher<VersionOp> {
        self.importer.clone()
    }

    pub(crate) async fn close(&self) {
        let _ = self.importer.close().await;
    }
}

/// Off the async threads: compiling loads each of the tool's scripts.
async fn compile(bundle: ToolBundle) -> Result<Result<Tool, ToolError>, ToolNodeError> {
    tokio::task::spawn_blocking(move || bundle.compile())
        .await
        .map_err(ToolNodeError::blobs)
}

struct VersionsJudge {
    store: ToolStore,
    authors: Arc<AuthorsGroup>,
}

impl Judge for VersionsJudge {
    type Message = VersionOp;
    type Accepted = IsByAnAuthor;

    fn topic_id(&self) -> TopicId {
        self.store.tool().versions_topic_id()
    }

    /// Nothing is refused here, or what comes after it in its author's log would
    /// never be judged: the store refuses what only an author does.
    async fn verdict(&self, operation: &ProcessedOperation<VersionOp>) -> Verdict<IsByAnAuthor> {
        let Some(seen) = operation.message().seen_author_changes() else {
            return Verdict::Accept(IsByAnAuthor(false));
        };
        let by = author(&operation.author());
        match self.authors.was_author(&by, seen).await {
            Ok(CouldWrite::Yes) => Verdict::Accept(IsByAnAuthor(true)),
            Ok(CouldWrite::No) => Verdict::Accept(IsByAnAuthor(false)),
            Ok(CouldWrite::NotKnownYet) => Verdict::Wait,
            Err(error) => {
                log::warn!("Could not tell who the tool's authors are: {error}");
                Verdict::Wait
            }
        }
    }

    fn ingest(
        &self,
        operation: &ProcessedOperation<VersionOp>,
        is_by_an_author: IsByAnAuthor,
    ) -> Result<(), StoreError> {
        let header = operation.processed().header();
        ingest_version(&self.store, operation.message(), is_by_an_author, header)
    }

    fn says_which_group(&self, op: &VersionOp) -> bool {
        matches!(op, VersionOp::StartAuthorsGroup { .. })
    }

    async fn group_changed(&self) -> Result<(), ToolNodeError> {
        self.authors.save_authors().await
    }
}

struct IsByAnAuthor(bool);

fn ingest_version(
    store: &ToolStore,
    version_op: &VersionOp,
    IsByAnAuthor(is_by_an_author): IsByAnAuthor,
    signed_with: &Header,
) -> Result<(), StoreError> {
    store.receive_version(&ReceivedVersionOp {
        hash: op_hash(signed_with),
        author: author(&signed_with.verifying_key),
        seq: u64::from(signed_with.seq_num),
        timestamp: signed_with.extensions.timestamp().into(),
        is_by_an_author,
        op: version_op.clone(),
    })
}

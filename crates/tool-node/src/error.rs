use tool::{
    Author, BlobHash, BundleHash, TopicId, api::NotStoredForPrivateTopic,
    queries_and_mutations::CodeError,
};
use tool_store::{EphemeralRefusal, MAX_BLOB_BYTES, StoreError};

use crate::VersionRefusal;

pub type Cause = Box<dyn std::error::Error + Send + Sync>;

#[derive(thiserror::Error, Debug)]
pub enum ToolNodeError {
    #[error("the tool's node could not start: {0}")]
    Spawn(#[source] Cause),
    #[error("the tool's database could not be opened: {0}")]
    Database(#[source] Cause),
    #[error("the operation could not be published: {0}")]
    Publish(#[source] Cause),
    #[error("the operation could not be published: p2panda could not process it")]
    NotProcessed,
    #[error("the operation could not be published: p2panda did not keep it")]
    NotKept,
    #[error("the operation could not be published: {}", NotStoredForPrivateTopic(*.0))]
    NotStoredForPrivateTopic(BlobHash),
    #[error("the relay could not be reached: {0}")]
    Relay(#[source] Cause),
    #[error("the relay could not be reached: there is no relay")]
    NoRelay,
    #[error("the private topic could not be reached: {0}")]
    Space(#[source] Cause),
    #[error("this device is not in that topic yet")]
    NotInTopicYet,
    #[error("{0} is not private")]
    NotPrivate(TopicId),
    #[error("that is not a key bundle")]
    NotAKeyBundle,
    #[error("{0} is nobody's key")]
    NobodysKey(Author),
    #[error("this device may only read in this private topic")]
    MayNotWrite,
    #[error("this device may not manage this private topic")]
    MayNotManage,
    #[error("{0} is in this private topic already")]
    AlreadyMember(Author),
    #[error("{0} is not in this private topic")]
    NotAMember(Author),
    #[error(
        "the short-lived message was not sent: only members who may write in a private topic can send in it"
    )]
    MayNotSend,
    #[error(transparent)]
    Ephemeral(#[from] EphemeralRefusal),
    #[error("the tool's blobs could not be kept or fetched: {0}")]
    Blobs(#[source] Cause),
    #[error("the tool's blobs could not be kept or fetched: the blob {0} is not on this device")]
    BlobNotHere(BlobHash),
    #[error("the tool's blobs could not be kept or fetched: the bundle {0} is not on this device")]
    BundleNotHere(BundleHash),
    #[error(
        "the tool's blobs could not be kept or fetched: a blob may weigh {} bytes",
        MAX_BLOB_BYTES
    )]
    BlobTooLarge,
    #[error("the tool's blobs could not be kept or fetched: it is not an encrypted blob")]
    NotAnEncryptedBlob,
    #[error("the input has no such file")]
    NoSuchFile,
    #[error(transparent)]
    Code(#[from] CodeError),
    #[error(
        "only the first {published} of the {total} things this writes could be published: {why}"
    )]
    PartlyPublished {
        published: usize,
        total: usize,
        #[source]
        why: Box<ToolNodeError>,
    },
    #[error(transparent)]
    Version(#[from] VersionRefusal),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl ToolNodeError {
    pub(crate) fn spawn(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Spawn(cause.into())
    }

    pub(crate) fn database(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Database(cause.into())
    }

    pub(crate) fn publish(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Publish(cause.into())
    }

    pub(crate) fn relay(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Relay(cause.into())
    }

    pub(crate) fn space(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Space(cause.into())
    }

    pub(crate) fn blobs(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Blobs(cause.into())
    }
}

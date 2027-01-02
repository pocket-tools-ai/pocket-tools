use tool::{
    Author, BlobHash, BundleHash, TopicId, api::NotStoredForPrivateGroup,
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
    #[error("the operation could not be published: {}", NotStoredForPrivateGroup(*.0))]
    NotStoredForPrivateGroup(BlobHash),
    #[error("the relay could not be reached: {0}")]
    Relay(#[source] Cause),
    #[error("the relay could not be reached: there is no relay")]
    NoRelay,
    #[error("the group could not be reached: {0}")]
    Group(#[source] Cause),
    #[error("this device is not in that topic yet")]
    NotInTopicYet,
    #[error("{0} is not a group: it has no members")]
    NotAGroup(TopicId),
    #[error("that is nobody's id nor a key bundle")]
    NotAMemberToAdd,
    #[error("a private group needs the key bundle of whoever is added, not only their id")]
    NeedsKeyBundle,
    #[error("{0} is nobody's key")]
    NobodysKey(Author),
    #[error("this device may only read in this group")]
    MayNotWrite,
    #[error("this device may not manage this group")]
    MayNotManage,
    #[error("{0} is in this group already")]
    AlreadyMember(Author),
    #[error("{0} is not in this group")]
    NotAMember(Author),
    #[error(
        "the short-lived message was not sent: only members who may write in a group can send in it"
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

    pub(crate) fn group(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Group(cause.into())
    }

    pub(crate) fn blobs(cause: impl Into<Cause>) -> Self {
        ToolNodeError::Blobs(cause.into())
    }
}

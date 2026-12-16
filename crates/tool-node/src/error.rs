use tool::{Author, BlobHash, BundleHash, TopicId, api::not_stored_for_private_topic};
use tool_store::{EphemeralRefusal, MAX_BLOB_BYTES, StoreError};

/// The variants that carry text carry what p2panda, iroh or the disk said.
#[derive(thiserror::Error, Debug)]
pub enum ToolNodeError {
    #[error("the tool's node could not start: {0}")]
    Spawn(String),
    #[error("the tool's database could not be opened: {0}")]
    Database(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
    #[error("the operation could not be published: p2panda could not process it")]
    NotProcessed,
    #[error("the operation could not be published: p2panda did not keep it")]
    NotKept,
    #[error("the operation could not be published: {}", not_stored_for_private_topic(.0))]
    NotStoredForPrivateTopic(BlobHash),
    #[error("the relay could not be reached: {0}")]
    Relay(String),
    #[error("the relay could not be reached: there is no relay")]
    NoRelay,
    #[error("{0}")]
    Space(String),
    #[error("this device is not in that topic yet")]
    NotInTopicYet,
    #[error("{0} is not private")]
    NotPrivate(TopicId),
    #[error("that is not a key bundle")]
    NotAKeyBundle,
    #[error("{0} is nobody's key")]
    NobodysKey(Author),
    #[error(
        "the short-lived message was not sent: only members who may write in a private topic can send in it"
    )]
    MayNotSend,
    #[error(transparent)]
    Ephemeral(#[from] EphemeralRefusal),
    #[error("the tool's blobs could not be kept or fetched: {0}")]
    Blobs(String),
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
    #[error(transparent)]
    Node(#[from] StoreError),
}

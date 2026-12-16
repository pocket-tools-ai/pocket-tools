//! The relay: somewhere always reachable that keeps every topic's logs and
//! the blobs they name, so devices that are never online at the same time
//! still catch up. The app hands the node one; the node only knows these
//! traits. It checks nothing: every device checks what it takes in.

#[cfg(feature = "testing")]
pub mod testing;

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};

use bytes::Bytes;
use p2panda::{
    Hash, Topic, VerifyingKey,
    operation::{Header, LogId, Operation},
};
use p2panda_core::Body;
pub use p2panda_core::SeqNum;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tool::BlobHash;

/// One author's log, written `<author>.<log id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuthorLog {
    pub author: VerifyingKey,
    pub log_id: LogId,
}

const SEPARATOR: char = '.';

impl fmt::Display for AuthorLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let log_id: String = self
            .log_id
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        write!(f, "{}{SEPARATOR}{log_id}", self.author.to_hex())
    }
}

impl FromStr for AuthorLog {
    type Err = anyhow::Error;

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        let (author, log_id) = key
            .split_once(SEPARATOR)
            .ok_or_else(|| anyhow::anyhow!("a log key has no '{SEPARATOR}': {key}"))?;
        Ok(AuthorLog {
            author: author.parse()?,
            log_id: LogId::from(log_id.parse::<Hash>()?),
        })
    }
}

impl Serialize for AuthorLog {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AuthorLog {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        key.parse().map_err(serde::de::Error::custom)
    }
}

/// The highest sequence number held of each log.
pub type Heights = BTreeMap<AuthorLog, SeqNum>;

/// An operation as a relay keeps it: the header exactly as it was signed, and
/// the body.
#[derive(Clone, Debug)]
pub struct RelayedOperation {
    pub header: Header,
    pub body: Option<Body>,
}

impl RelayedOperation {
    pub fn from_bytes(header: &[u8], body: Option<&[u8]>) -> Result<Self, anyhow::Error> {
        Ok(RelayedOperation {
            header: Header::decode(header)?,
            body: body.map(Body::from_bytes),
        })
    }

    /// p2panda only encodes a header through its own codec, so that it always
    /// turns back into the exact bytes it was signed over.
    pub fn header_bytes(&self) -> Vec<u8> {
        self.header.encode()
    }

    pub fn body_bytes(&self) -> Option<Vec<u8>> {
        self.body.as_ref().map(Body::to_bytes)
    }

    pub fn log(&self) -> AuthorLog {
        AuthorLog {
            author: self.header.verifying_key,
            log_id: self.header.extensions.log_id(),
        }
    }

    pub fn seq(&self) -> SeqNum {
        self.header.seq_num
    }
}

impl From<RelayedOperation> for Operation {
    fn from(operation: RelayedOperation) -> Self {
        Operation {
            hash: operation.header.hash(),
            header: operation.header,
            body: operation.body,
        }
    }
}

/// What the relay answers about one topic.
pub struct Synced {
    /// Only the logs the relay holds to another height than the device sent:
    /// `None` is a log it holds nothing of. Every other log the device
    /// named, the relay holds up to the height sent.
    pub differing: BTreeMap<AuthorLog, Option<SeqNum>>,
    /// Ordered by log, then sequence number. May be only the first of them: the
    /// node asks again from where they end.
    pub operations: Vec<RelayedOperation>,
}

impl Synced {
    pub fn is_empty(&self) -> bool {
        self.differing.is_empty() && self.operations.is_empty()
    }
}

/// What the relay holds of a topic, from the heights `sent` to it and what
/// it `answered`: no answer is a topic it holds exactly as sent.
pub fn held_by_relay(sent: &Heights, answered: Option<&Synced>) -> Heights {
    let mut held = sent.clone();
    for (log, height) in answered.iter().flat_map(|synced| &synced.differing) {
        match height {
            Some(height) => held.insert(*log, *height),
            None => held.remove(log),
        };
    }
    held
}

/// Where every topic's logs are kept. It is asked about several topics at
/// once, so a node makes one request however many it has open.
#[async_trait::async_trait]
pub trait OperationRelay: Send + Sync + 'static {
    /// For each topic the relay holds otherwise than `ours` says: where it
    /// differs, and what it holds above `ours`, logs missing from `ours`
    /// whole. A topic it holds exactly as `ours` says is left out, so asking
    /// again while nothing changes is answered with nothing.
    async fn sync(
        &self,
        ours: &BTreeMap<Topic, Heights>,
    ) -> Result<BTreeMap<Topic, Synced>, anyhow::Error>;

    /// Keeps the operations of each topic; what the relay holds already
    /// stays as it is.
    async fn store(
        &self,
        operations: BTreeMap<Topic, Vec<RelayedOperation>>,
    ) -> Result<(), anyhow::Error>;
}

/// Where blobs are kept, each in its verified streaming (BAO) encoding: the
/// size, the tree and the data, which the node checks against the hash as it
/// takes it in.
#[async_trait::async_trait]
pub trait BlobRelay: Send + Sync + 'static {
    /// The blob's size, read from the front of its encoding, if the relay has
    /// it.
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error>;

    /// The blob's encoding, unless the size at its front is over `max_size`:
    /// then only that front is taken. An encoding longer than a blob of that
    /// size has is refused.
    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<Got, anyhow::Error>;

    /// Keeps the blob's encoding; one the relay has stays as it is.
    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error>;
}

/// What came of asking the relay for a blob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Got {
    Missing,
    /// The blob weighs this many bytes, more than was asked for.
    TooLarge(u64),
    Encoded(Bytes),
}

/// The size of the blob an encoding starts with.
pub fn size_at_front(encoded: &[u8]) -> Option<u64> {
    encoded
        .first_chunk::<8>()
        .map(|size| u64::from_le_bytes(*size))
}

/// The relay the app hands a node.
#[derive(Clone)]
pub struct Relays {
    pub operations: Arc<dyn OperationRelay>,
    pub blobs: Arc<dyn BlobRelay>,
}

/// How long a blob of `size` bytes is encoded: its size, then a pair of
/// hashes for every 16 KiB chunk group, then the data.
pub fn encoded_length(size: u64) -> u64 {
    size.saturating_add(8 + size.div_ceil(16 * 1024) * 64)
}

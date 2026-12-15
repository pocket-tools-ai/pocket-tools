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

pub struct Synced {
    pub heights: Heights,
    /// Ordered by log, then sequence number. May be only the first of them: the
    /// node asks again from where they end.
    pub operations: Vec<RelayedOperation>,
}

/// Where every topic's logs are kept. It is asked about several topics at
/// once, so a node makes one request however many it has open.
#[async_trait::async_trait]
pub trait OperationRelay: Send + Sync + 'static {
    /// For each topic asked about, the relay's heights for every log in it,
    /// and what it holds above `ours`: logs missing from `ours` come whole.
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

    /// The blob's encoding, if the relay has it. Refuses more than
    /// `max_encoded` bytes.
    async fn get(&self, blob: &BlobHash, max_encoded: u64) -> Result<Option<Bytes>, anyhow::Error>;

    /// Keeps the blob's encoding; one the relay has stays as it is.
    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error>;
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
    8 + size + size.div_ceil(16 * 1024) * 64
}

//! The relay: somewhere always reachable that keeps every topic's logs and
//! the blobs they name, so devices that are never online at the same time
//! still catch up. The app hands the node one; the node only knows these
//! traits. It checks nothing: every device checks what it takes in.

pub(crate) mod sync;

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};

use bytes::Bytes;
use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use p2panda::{
    Hash, Topic, VerifyingKey,
    operation::{Header, LogId, Operation},
};
use p2panda_core::{Body, SeqNum};
use tool::BlobHash;

use crate::{
    Blobs,
    blobs::{MAX_BLOB_BYTES, blob_hash},
};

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

/// Where every topic's logs are kept.
#[async_trait::async_trait]
pub trait OperationRelay: Send + Sync + 'static {
    /// The relay's heights for every log in the topic, and what it holds above
    /// `ours`: logs missing from `ours` come whole.
    async fn sync(&self, topic: &Topic, ours: &Heights) -> Result<Synced, anyhow::Error>;

    /// Keeps the operations; what the relay holds already stays as it is.
    async fn store(
        &self,
        topic: &Topic,
        operations: Vec<RelayedOperation>,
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

/// Hands the blob to the relay, unless it has it.
pub(crate) async fn upload_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), anyhow::Error> {
    if relay.size(&blob_hash(hash)).await?.is_some() {
        return Ok(());
    }
    let encoded = blobs
        .store()
        .export_bao(hash, ChunkRanges::all())
        .bao_to_vec()
        .await?;
    relay.put(&blob_hash(hash), encoded.into()).await
}

/// Why a blob could not be fetched from someone.
pub(crate) enum Missed {
    /// Larger than any blob may be: nobody is asked for it again.
    TooLarge(u64),
    Failed(String),
}

/// Takes the blob from the relay into `blobs`, asking its size first, so
/// nobody can fill this device, and checking every chunk against the hash.
pub(crate) async fn download_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), Missed> {
    let failed = |error: anyhow::Error| Missed::Failed(error.to_string());
    let blob = blob_hash(hash);
    let Some(size) = relay.size(&blob).await.map_err(failed)? else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    if size > MAX_BLOB_BYTES {
        return Err(Missed::TooLarge(size));
    }
    let Some(encoded) = relay
        .get(&blob, encoded_length(size))
        .await
        .map_err(failed)?
    else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    blobs
        .store()
        .import_bao_bytes(hash, ChunkRanges::all(), encoded)
        .await
        .map_err(|error| Missed::Failed(format!("it does not match its hash: {error}")))
}


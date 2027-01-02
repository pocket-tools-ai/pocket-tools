//! A relay keeps logs and blobs for devices that are never online at the same
//! time. It is not trusted: every device checks what it takes in.

#[cfg(feature = "testing")]
pub mod testing;

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};

use bytes::Bytes;
use p2panda::{
    Hash, Topic, VerifyingKey,
    operation::{LogId, Operation},
};
pub use p2panda_core::SeqNum;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tool::{Author, BlobHash, BundleHash, InviteCode, NetworkId};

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

/// The highest sequence number held of each log, not how many operations.
pub type Heights = BTreeMap<AuthorLog, SeqNum>;

pub fn author_log_of(operation: &Operation) -> AuthorLog {
    AuthorLog {
        author: operation.header.verifying_key,
        log_id: operation.header.extensions.log_id(),
    }
}

pub fn seq_num_of(operation: &Operation) -> SeqNum {
    operation.header.seq_num
}

/// The relay numbers each change to a topic's logs higher than those before.
/// The default is before every change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChangeNumber(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Changes {
    pub heights: Heights,
    pub last: ChangeNumber,
}

/// From the operation at `seq` on: those before it are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
pub enum Refusal {
    NotSigned {
        seq: SeqNum,
    },
    NotItsBody {
        seq: SeqNum,
    },
    NotOfTopic {
        seq: SeqNum,
    },
    NotNext {
        seq: SeqNum,
        next: SeqNum,
    },
    /// The log forked.
    NotLinked {
        seq: SeqNum,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct RefusedLog {
    pub topic: Topic,
    pub log: AuthorLog,
    #[serde(flatten)]
    pub refusal: Refusal,
}

/// What is above each height; `None` for a log nothing is held of.
pub type Wanted = BTreeMap<Topic, BTreeMap<AuthorLog, Option<SeqNum>>>;

#[async_trait::async_trait]
pub trait OperationRelay: Send + Sync + 'static {
    /// Topics with no change since are left out.
    async fn changes(
        &self,
        since: &BTreeMap<Topic, ChangeNumber>,
    ) -> Result<BTreeMap<Topic, Changes>, anyhow::Error>;

    /// By log then sequence number. May be only the first of them: the node
    /// asks again from where they end.
    async fn operations(
        &self,
        wanted: &Wanted,
    ) -> Result<BTreeMap<Topic, Vec<Operation>>, anyhow::Error>;

    /// Each log must be in order. The relay may wake the devices of `network`
    /// that follow a topic with something new.
    async fn store(
        &self,
        network: &NetworkId,
        operations: BTreeMap<Topic, Vec<Operation>>,
    ) -> Result<Vec<RefusedLog>, anyhow::Error>;
}

/// Blobs are in their verified streaming (BAO) encoding, which the node checks
/// against the hash.
#[async_trait::async_trait]
pub trait BlobRelay: Send + Sync + 'static {
    /// Takes only the size at the front if it is over `max_size`. An encoding
    /// longer than a blob of its size has is refused.
    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<RelayBlob, anyhow::Error>;

    /// Asked before `put`, which sends the whole blob.
    async fn has(&self, blob: &BlobHash) -> Result<bool, anyhow::Error>;

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelayBlob {
    Missing,
    /// What the relay says it weighs: only the encoding would prove it.
    TooLarge(u64),
    Encoded(Bytes),
}

pub fn blob_size_from_encoding(encoded: &[u8]) -> Option<u64> {
    encoded
        .first_chunk::<8>()
        .map(|size| u64::from_le_bytes(*size))
}

/// Whoever opens a link checks that `author` is the one the genesis of `bundle` names: anyone can
/// make a link of their own to a tool they have, which its authors could not reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct InvitedTool {
    pub author: Author,
    pub bundle: BundleHash,
}

/// What the relay has to know of a tool to let its authors share its link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedTool {
    pub network: NetworkId,
    /// Who made it, as its genesis says.
    pub made_by: Author,
    /// Who may change its link from now on.
    pub authors: Vec<Author>,
}

/// A tool has one invite link at a time, with the code the relay keeps for it.
#[async_trait::async_trait]
pub trait InviteLinks: Send + Sync + 'static {
    /// `None` for a code that is no tool's, or not any more since its link was reset.
    async fn open_invite_link(
        &self,
        code: &InviteCode,
    ) -> Result<Option<InvitedTool>, anyhow::Error>;

    /// `None` while the tool's authors have published no link.
    async fn invite_code_of(
        &self,
        made_by: &Author,
        network: &NetworkId,
    ) -> Result<Option<InviteCode>, anyhow::Error>;

    /// Its code stays the same whatever `bundle` it had before. `None` if this device may not
    /// change it: whoever made the tool publishes its first link, and says who else may.
    async fn publish_invite_link(
        &self,
        tool: &LinkedTool,
        bundle: &BundleHash,
    ) -> Result<Option<InviteCode>, anyhow::Error>;

    /// The code it had before leads nowhere from now on. `None` as in `publish_invite_link`.
    async fn reset_invite_link(
        &self,
        tool: &LinkedTool,
        bundle: &BundleHash,
    ) -> Result<Option<InviteCode>, anyhow::Error>;
}

#[derive(Clone)]
pub struct Relays {
    pub operations: Arc<dyn OperationRelay>,
    pub blobs: Arc<dyn BlobRelay>,
}

/// The size, a pair of hashes for every 16 KiB chunk group, then the data.
pub fn encoded_length(size: u64) -> u64 {
    size.saturating_add(8 + size.div_ceil(16 * 1024) * 64)
}

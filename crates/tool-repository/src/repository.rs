use std::{path::Path, sync::Arc, time::Duration};

use bytes::Bytes;
use iroh_blobs::{
    Hash,
    api::{Store, proto::BlobStatus},
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};
use n0_future::StreamExt;
use tokio::sync::{Semaphore, broadcast};
use tool::ToolBundle;
use tool_checks::{Finding, FindingKind, Report};

/// What a node takes in and checks.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The largest `.tool` file kept, zipped.
    pub max_tool_bytes: u64,
    /// What a `.tool` file may unpack to while it is checked.
    pub max_unpacked_bytes: u64,
    /// Checks run rules: at most this many at once, from any source.
    pub concurrent_checks: usize,
    /// Whether other nodes may push tools here to be kept: an always-on
    /// server does, a phone only keeps what its person installs.
    pub accept_pushes: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            max_tool_bytes: 1024 * 1024,
            max_unpacked_bytes: 16 * 1024 * 1024,
            concurrent_checks: std::thread::available_parallelism().map_or(1, |n| n.get()),
            accept_pushes: false,
        }
    }
}

/// What happened to a kept tool, for whoever decides what to stop keeping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Uploaded or pushed, and it passed the checks.
    Kept { hash: String, size: u64 },
    /// Sent again while already kept.
    Reshared { hash: String },
    /// Fetched whole over iroh.
    Fetched { hash: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub hash: String,
    pub size: u64,
    /// False when the node already had it; then it counts as a re-share.
    pub new: bool,
    pub report: Report,
}

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("too many tools are being checked right now: try again in a moment")]
pub struct Busy;

#[derive(thiserror::Error, Debug)]
pub enum AddError {
    #[error("the file is {size} bytes; tools are kept up to {max} bytes")]
    TooLarge { size: u64, max: u64 },
    #[error("the tool does not pass the checks")]
    Refused(Report),
    #[error(transparent)]
    Busy(#[from] Busy),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// A node's tool store: `.tool` files that passed every check, kept in
/// iroh-blobs under their hash so any node can fetch them from any other. A
/// named tag on a blob is what keeps it: untagged blobs, such as a pushed tool
/// that failed its checks, are garbage collected.
pub struct ToolRepository {
    blobs: FsStore,
    policy: Policy,
    check_slots: Arc<Semaphore>,
    events: broadcast::Sender<Event>,
}

const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);
const TAG_PREFIX: &str = "tool-";
// Room for a burst of uploads before a slow subscriber lags; one that does
// is told so and can catch up with `kept`.
const EVENTS_BUFFERED: usize = 1024;

fn tag(hash: &str) -> String {
    format!("{TAG_PREFIX}{hash}")
}

impl ToolRepository {
    pub async fn open(dir: &Path, policy: Policy) -> anyhow::Result<Arc<Self>> {
        std::fs::create_dir_all(dir)?;
        let blobs_dir = dir.join("blobs");
        let mut options = Options::new(&blobs_dir);
        options.gc = Some(GcConfig {
            interval: GC_INTERVAL,
            add_protected: None,
        });
        let blobs = FsStore::load_with_opts(blobs_dir.join("blobs.db"), options).await?;
        Ok(Arc::new(ToolRepository {
            blobs,
            check_slots: Arc::new(Semaphore::new(policy.concurrent_checks.max(1))),
            policy,
            events: broadcast::channel(EVENTS_BUFFERED).0,
        }))
    }

    pub fn blobs(&self) -> &Store {
        &self.blobs
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    /// Every tool kept, re-shared or fetched from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    pub(crate) fn emit(&self, event: Event) {
        // No subscribers is fine: a phone keeps tools without counting them.
        self.events.send(event).ok();
    }

    /// Every check, storing nothing.
    pub async fn check(self: &Arc<Self>, zip: Bytes, seed: u32) -> Result<Report, Busy> {
        if let Err(error) = self.size_allowed(zip.len() as u64) {
            return Ok(Report::refusing(Finding::new(
                FindingKind::TooLarge,
                "",
                error.to_string(),
            )));
        }
        self.check_off_runtime(zip, seed).await
    }

    // The permit goes into the blocking task: if the caller gives up, the
    // check still runs to the end and keeps its slot until then.
    async fn check_off_runtime(self: &Arc<Self>, zip: Bytes, seed: u32) -> Result<Report, Busy> {
        let permit = self
            .check_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Busy)?;
        let checking = self.clone();
        let checked = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let bundle = match ToolBundle::from_zip(&zip, checking.policy.max_unpacked_bytes) {
                Ok(bundle) => bundle,
                Err(error) => {
                    return Report::refusing(Finding::new(
                        FindingKind::NotATool,
                        "",
                        format!("this is not a .tool file: {error}"),
                    ));
                }
            };
            tool_checks::check(&bundle, seed)
        })
        .await;
        Ok(checked.unwrap_or_else(|error| {
            Report::refusing(Finding::new(
                FindingKind::CheckCrashed,
                "",
                format!("checking the tool failed: {error}"),
            ))
        }))
    }

    /// Keeps the tool if it passes every check. A tool already kept is not
    /// checked again, and counts as a re-share.
    pub async fn add(self: &Arc<Self>, zip: Bytes) -> Result<Added, AddError> {
        self.size_allowed(zip.len() as u64)?;
        let hash = Hash::from(blake3::hash(&zip)).to_hex();
        let size = zip.len() as u64;
        if self.is_kept(&hash).await? {
            self.emit(Event::Reshared { hash: hash.clone() });
            return Ok(Added {
                hash,
                size,
                new: false,
                report: Report {
                    valid: true,
                    ..Report::default()
                },
            });
        }
        let report = self.check_off_runtime(zip.clone(), 1).await?;
        if !report.valid {
            return Err(AddError::Refused(report));
        };
        self.blobs
            .add_bytes(zip)
            .with_named_tag(tag(&hash))
            .await
            .map_err(anyhow::Error::from)?;
        self.emit(Event::Kept {
            hash: hash.clone(),
            size,
        });
        Ok(Added {
            hash,
            size,
            new: true,
            report,
        })
    }

    /// A tool another node pushed over iroh: kept like an upload if it passes
    /// the checks, otherwise left untagged for the garbage collector.
    pub async fn adopt_pushed(self: &Arc<Self>, hash: Hash) -> Result<Added, AddError> {
        // iroh-blobs can't tell how big a push is until it has stored it, so
        // at least don't read an oversized one into memory.
        match self.blobs.status(hash).await.map_err(anyhow::Error::from)? {
            BlobStatus::Complete { size } => self.size_allowed(size)?,
            _ => return Err(anyhow::anyhow!("the pushed tool is not complete").into()),
        }
        let zip = self
            .blobs
            .get_bytes(hash)
            .await
            .map_err(anyhow::Error::from)?;
        self.add(zip).await
    }

    pub async fn is_kept(&self, hash: &str) -> anyhow::Result<bool> {
        Ok(self.blobs.tags().get(tag(hash)).await?.is_some())
    }

    /// Every tool this node keeps, with its size.
    pub async fn kept(&self) -> anyhow::Result<Vec<(String, u64)>> {
        let mut tags = self.blobs.tags().list_prefix(TAG_PREFIX).await?;
        let mut kept = Vec::new();
        while let Some(tag) = tags.next().await {
            let hash = tag?.hash;
            if let BlobStatus::Complete { size } = self.blobs.status(hash).await? {
                kept.push((hash.to_hex().to_string(), size));
            }
        }
        Ok(kept)
    }

    /// The `.tool` file, if this node keeps it.
    pub async fn bytes(&self, hash: &str) -> anyhow::Result<Option<Bytes>> {
        if !self.is_kept(hash).await? {
            return Ok(None);
        }
        let hash: Hash = hash.parse()?;
        Ok(Some(self.blobs.get_bytes(hash).await?))
    }

    /// Stops keeping the tool; the garbage collector frees its blob.
    pub async fn forget(&self, hash: &str) -> anyhow::Result<()> {
        self.blobs.tags().delete(tag(hash)).await?;
        Ok(())
    }

    fn size_allowed(&self, size: u64) -> Result<(), AddError> {
        if size > self.policy.max_tool_bytes {
            return Err(AddError::TooLarge {
                size,
                max: self.policy.max_tool_bytes,
            });
        }
        Ok(())
    }
}

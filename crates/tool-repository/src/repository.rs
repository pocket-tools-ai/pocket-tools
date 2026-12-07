use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use iroh_blobs::{
    Hash,
    api::{Store, proto::BlobStatus},
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tokio::sync::Semaphore;
use tool::ToolBundle;
use tool_checks::Report;

use crate::database::{Database, EventKind, Scoring, StoredTool};

/// How much a node keeps and when it lets tools go.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The largest `.tool` file kept, zipped.
    pub max_tool_bytes: u64,
    /// What a `.tool` file may unpack to while it is checked.
    pub max_unpacked_bytes: u64,
    /// Eviction starts above `high_watermark` of this and stops below
    /// `low_watermark` of it.
    pub quota_bytes: u64,
    pub high_watermark: f64,
    pub low_watermark: f64,
    pub scoring: Scoring,
    /// Checks run rules: at most this many at once, from any source.
    pub concurrent_checks: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            max_tool_bytes: 1024 * 1024,
            max_unpacked_bytes: 16 * 1024 * 1024,
            quota_bytes: 10 * 1024 * 1024 * 1024,
            high_watermark: 0.8,
            low_watermark: 0.6,
            scoring: Scoring::default(),
            concurrent_checks: std::thread::available_parallelism().map_or(1, |n| n.get()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub tool: StoredTool,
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
/// iroh-blobs under their hash so any node can fetch them from any other.
pub struct ToolRepository {
    blobs: FsStore,
    database: Mutex<Database>,
    validator: JsonSchemaValidator,
    sandbox: QuickJsSandbox,
    policy: Policy,
    check_slots: Arc<Semaphore>,
}

const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Tags this node holds on the tools it keeps; untagged blobs, such as a
/// pushed tool that failed its checks, are garbage collected.
const TAG_PREFIX: &str = "tool-";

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
        let database = Database::open(&dir.join("tools.sqlite"))?;
        Ok(Arc::new(ToolRepository {
            blobs,
            database: Mutex::new(database),
            validator: JsonSchemaValidator::default(),
            sandbox: QuickJsSandbox::default(),
            check_slots: Arc::new(Semaphore::new(policy.concurrent_checks.max(1))),
            policy,
        }))
    }

    pub fn blobs(&self) -> &Store {
        &self.blobs
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    /// Every check, storing nothing.
    pub async fn check(self: &Arc<Self>, zip: Bytes, seed: u32) -> Result<Report, Busy> {
        if let Err(error) = self.size_allowed(zip.len() as u64) {
            return Ok(refusal(error.to_string()));
        }
        Ok(self.check_off_runtime(zip, seed).await?.1)
    }

    // The permit goes into the blocking task: if the caller gives up, the
    // check still runs to the end and keeps its slot until then.
    async fn check_off_runtime(
        self: &Arc<Self>,
        zip: Bytes,
        seed: u32,
    ) -> Result<(Option<ToolBundle>, Report), Busy> {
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
                Err(error) => return (None, refusal(format!("this is not a .tool file: {error}"))),
            };
            let report = tool_checks::check(&bundle, &checking.validator, &checking.sandbox, seed);
            (Some(bundle), report)
        })
        .await;
        Ok(checked
            .unwrap_or_else(|error| (None, refusal(format!("checking the tool failed: {error}")))))
    }

    /// Keeps the tool if it passes every check. A tool already kept is not
    /// checked again, and counts as a re-share.
    pub async fn add(self: &Arc<Self>, zip: Bytes) -> Result<Added, AddError> {
        self.size_allowed(zip.len() as u64)?;
        let hash = Hash::from(blake3::hash(&zip)).to_hex();
        if let Some(tool) = self.stored(&hash)? {
            self.record(&hash, EventKind::Reshare)?;
            return Ok(Added {
                tool,
                new: false,
                report: Report {
                    valid: true,
                    ..Report::default()
                },
            });
        }
        let (bundle, report) = self.check_off_runtime(zip.clone(), 1).await?;
        let Some(bundle) = bundle.filter(|_| report.valid) else {
            return Err(AddError::Refused(report));
        };
        self.blobs
            .add_bytes(zip.clone())
            .with_named_tag(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(anyhow::Error::from)?;
        let stored = StoredTool {
            hash: hash.clone(),
            manifest: serde_json::to_value(bundle.tool().map_err(anyhow::Error::from)?.manifest)
                .map_err(anyhow::Error::from)?,
            size: zip.len() as u64,
            uploaded_at: now(),
        };
        {
            let database = self.database()?;
            database.insert_tool(&stored).map_err(anyhow::Error::from)?;
            database
                .record(&hash, EventKind::Upload, stored.uploaded_at)
                .map_err(anyhow::Error::from)?;
        }
        Ok(Added {
            tool: stored,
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

    pub fn stored(&self, hash: &str) -> anyhow::Result<Option<StoredTool>> {
        Ok(self.database()?.tool(hash)?)
    }

    pub fn downloads(&self, hash: &str) -> anyhow::Result<u64> {
        Ok(self.database()?.downloads(hash)?)
    }

    pub async fn bytes(&self, hash: &str) -> anyhow::Result<Option<Bytes>> {
        if self.stored(hash)?.is_none() {
            return Ok(None);
        }
        let hash: Hash = hash.parse()?;
        Ok(Some(self.blobs.get_bytes(hash).await?))
    }

    pub fn record(&self, hash: &str, kind: EventKind) -> anyhow::Result<()> {
        self.database()?.record(hash, kind, now())?;
        Ok(())
    }

    /// Above the high watermark, lets the lowest-scoring tools go until
    /// usage is below the low one. Returns their hashes.
    pub async fn evict(&self) -> anyhow::Result<Vec<String>> {
        let to_evict = {
            let database = self.database()?;
            let mut used = database.total_size()?;
            let quota = self.policy.quota_bytes as f64;
            if (used as f64) <= quota * self.policy.high_watermark {
                return Ok(Vec::new());
            }
            let mut chosen = Vec::new();
            for (hash, size, _) in database.ranked(self.policy.scoring, now())? {
                if (used as f64) < quota * self.policy.low_watermark {
                    break;
                }
                used = used.saturating_sub(size);
                chosen.push(hash);
            }
            chosen
        };
        for hash in &to_evict {
            self.blobs
                .tags()
                .delete(format!("{TAG_PREFIX}{hash}"))
                .await?;
            self.database()?.delete_tool(hash)?;
        }
        Ok(to_evict)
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

    fn database(&self) -> anyhow::Result<std::sync::MutexGuard<'_, Database>> {
        self.database
            .lock()
            .map_err(|_| anyhow::anyhow!("the tool database lock was poisoned"))
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn refusal(problem: String) -> Report {
    Report {
        valid: false,
        problems: vec![problem],
        notes: Vec::new(),
    }
}

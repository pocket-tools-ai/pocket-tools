use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use iroh_blobs::{
    Hash,
    api::Store,
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;

use crate::{
    Report,
    checks::check_zip,
    database::{Database, EventKind, Scoring, StoredTool},
};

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

#[derive(thiserror::Error, Debug)]
pub enum AddError {
    #[error("the file is {size} bytes; tools are kept up to {max} bytes")]
    TooLarge { size: u64, max: u64 },
    #[error("the tool does not pass the checks")]
    Refused(Report),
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
            policy,
        }))
    }

    pub fn blobs(&self) -> &Store {
        &self.blobs
    }

    pub fn policy(&self) -> Policy {
        self.policy
    }

    /// Every check, storing nothing. Runs rules, so call it off the async
    /// runtime's threads.
    pub fn check(&self, zip: &[u8], seed: u32) -> Report {
        if let Err(error) = self.size_allowed(zip.len() as u64) {
            return Report {
                valid: false,
                problems: vec![error.to_string()],
                notes: Vec::new(),
            };
        }
        check_zip(
            zip,
            self.policy.max_unpacked_bytes,
            &self.validator,
            &self.sandbox,
            seed,
        )
        .1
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
        let checking = self.clone();
        let checked = zip.clone();
        let (tool, report) = tokio::task::spawn_blocking(move || {
            check_zip(
                &checked,
                checking.policy.max_unpacked_bytes,
                &checking.validator,
                &checking.sandbox,
                1,
            )
        })
        .await
        .map_err(anyhow::Error::from)?;
        let Some(tool) = tool.filter(|_| report.valid) else {
            return Err(AddError::Refused(report));
        };
        self.blobs
            .add_bytes(zip.clone())
            .with_named_tag(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(anyhow::Error::from)?;
        let stored = StoredTool {
            hash: hash.clone(),
            manifest: serde_json::to_value(&tool.manifest).map_err(anyhow::Error::from)?,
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

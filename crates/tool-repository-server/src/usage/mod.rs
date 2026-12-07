use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::sync::broadcast::error::RecvError;
use tool_repository::{Event, ToolRepository};

mod database;

pub use database::Scoring;
use database::{Database, EventKind};

/// How much the server keeps before it lets the least used tools go.
#[derive(Clone, Copy, Debug)]
pub struct Quota {
    /// Eviction starts above `high_watermark` of this and stops below
    /// `low_watermark` of it.
    pub bytes: u64,
    pub high_watermark: f64,
    pub low_watermark: f64,
    pub scoring: Scoring,
}

impl Default for Quota {
    fn default() -> Self {
        Quota {
            bytes: 10 * 1024 * 1024 * 1024,
            high_watermark: 0.8,
            low_watermark: 0.6,
            scoring: Scoring::default(),
        }
    }
}

const EVICTION_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// How much each tool the server keeps is used, to decide what to stop
/// keeping once the quota fills up.
pub struct Usage {
    database: Mutex<Database>,
    quota: Quota,
}

impl Usage {
    /// Records what `repository` keeps from now on, evicting after each tool
    /// kept and every hour.
    pub fn open(
        path: &Path,
        quota: Quota,
        repository: Arc<ToolRepository>,
    ) -> anyhow::Result<Arc<Self>> {
        let usage = Arc::new(Usage {
            database: Mutex::new(Database::open(path)?),
            quota,
        });
        usage.track(repository);
        Ok(usage)
    }

    pub fn record(&self, event: &Event) -> anyhow::Result<()> {
        let database = self.database()?;
        let at = now();
        match event {
            Event::Kept { hash, size } => {
                database.insert_tool(hash, *size)?;
                database.record(hash, EventKind::Upload, at)?;
            }
            Event::Reshared { hash } => database.record(hash, EventKind::Reshare, at)?,
            Event::Fetched { hash } => database.record(hash, EventKind::Download, at)?,
        }
        Ok(())
    }

    pub fn record_download(&self, hash: &str) -> anyhow::Result<()> {
        self.database()?.record(hash, EventKind::Download, now())?;
        Ok(())
    }

    /// Above the high watermark, lets the lowest-scoring tools go until usage
    /// is below the low one. Returns their hashes.
    pub async fn evict(&self, repository: &ToolRepository) -> anyhow::Result<Vec<String>> {
        let to_evict = {
            let database = self.database()?;
            let mut used = database.total_size()?;
            let quota = self.quota.bytes as f64;
            if (used as f64) <= quota * self.quota.high_watermark {
                return Ok(Vec::new());
            }
            let mut chosen = Vec::new();
            for (hash, size, _) in database.ranked(self.quota.scoring, now())? {
                if (used as f64) < quota * self.quota.low_watermark {
                    break;
                }
                used = used.saturating_sub(size);
                chosen.push(hash);
            }
            chosen
        };
        for hash in &to_evict {
            repository.forget(hash).await?;
            self.database()?.delete_tool(hash)?;
        }
        Ok(to_evict)
    }

    fn track(self: &Arc<Self>, repository: Arc<ToolRepository>) {
        let mut events = repository.subscribe();
        let usage = self.clone();
        tokio::spawn(async move {
            let mut every_hour = tokio::time::interval(EVICTION_INTERVAL);
            loop {
                tokio::select! {
                    event = events.recv() => match event {
                        Ok(event) => {
                            if let Err(error) = usage.record(&event) {
                                tracing::error!("recording {event:?} failed: {error:#}");
                            }
                            if matches!(event, Event::Kept { .. }) {
                                usage.evict_logged(&repository).await;
                            }
                        }
                        // Scores may be a little off, but every kept tool
                        // must count towards the quota.
                        Err(RecvError::Lagged(missed)) => {
                            tracing::warn!(missed, "fell behind the repository's events");
                            if let Err(error) = usage.catch_up(&repository).await {
                                tracing::error!("catching up failed: {error:#}");
                            }
                        }
                        Err(RecvError::Closed) => return,
                    },
                    _ = every_hour.tick() => usage.evict_logged(&repository).await,
                }
            }
        });
    }

    async fn catch_up(&self, repository: &ToolRepository) -> anyhow::Result<()> {
        for (hash, size) in repository.kept().await? {
            self.database()?.insert_tool(&hash, size)?;
        }
        Ok(())
    }

    async fn evict_logged(&self, repository: &ToolRepository) {
        match self.evict(repository).await {
            Ok(evicted) if !evicted.is_empty() => {
                tracing::info!(count = evicted.len(), "evicted tools")
            }
            Ok(_) => {}
            Err(error) => tracing::error!("eviction failed: {error:#}"),
        }
    }

    fn database(&self) -> anyhow::Result<MutexGuard<'_, Database>> {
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

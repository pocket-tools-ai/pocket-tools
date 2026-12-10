//! Moving along a tool's versions: its author publishes a bundle as the
//! newest one, and every device that has the tool fetches it, checks it, and
//! has it ready to move to. Zips are kept and exchanged through the
//! `Bundles` the node is opened with.
//!
//! A version never moves or rewrites data: the tool's network stays the
//! same, every operation is still judged by the rules it was written under,
//! and each bundle carries the rules of the versions before it. So the worst
//! a version can do is read old data badly, which the next one can put
//! right.

use std::{
    path::Path,
    sync::{Arc, Weak},
    time::Duration,
};

use futures::StreamExt;
use tool::{Tool, ToolBundle};

use crate::{Credentials, ToolNode, ToolNodeError, Version};

/// What a fetched zip may unpack to, so a version can't fill the device.
pub const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

/// Where tools' zips are kept and exchanged, each named by its hash.
#[async_trait::async_trait]
pub trait Bundles: Send + Sync {
    /// Keeps the zip on this device; gives its hash.
    async fn keep(&self, zip: &[u8]) -> Result<String, String>;
    /// Hands the zip to wherever other devices fetch zips from.
    async fn share(&self, zip: Vec<u8>) -> Result<(), String>;
    /// The zip with this hash: from this device, or fetched from where zips
    /// are shared and kept.
    async fn fetch(&self, hash: &str) -> Result<Vec<u8>, String>;
}

/// Where a device stands with the author's newest version.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// It runs it.
    UpToDate,
    /// Fetched and checked: the tool it makes, and the hash of its zip.
    Ready { tool: Arc<Tool>, bundle: String },
    /// It could not be fetched for now: not the author's doing, so nothing
    /// is held against the version.
    Later(String),
    /// Not a version this device can move to: it stays on the one it has.
    Refused(String),
}

/// Why a device that runs `current` can't move to `tool`, the bundle the
/// version `newest` pins, if it can't. `versions` are all the author
/// published up to it.
fn sound(
    tool: &Tool,
    current: &Tool,
    newest: &Version,
    versions: &[Version],
) -> Result<(), String> {
    if tool.origin() != current.origin() {
        return Err("its bundle is another tool's".to_string());
    }
    if tool.rules_hash() != newest.rules {
        return Err("its rules are not the ones it names".to_string());
    }
    // Everything written so far keeps the rules it is judged by.
    if versions
        .iter()
        .any(|version| tool.rules(&version.rules).is_none())
    {
        return Err("it does not carry the rules of the versions before it".to_string());
    }
    Ok(())
}

/// How long a write waits for the version it is written under to arrive.
pub(crate) const WRITABLE_PATIENCE: Duration = Duration::from_secs(5);

impl ToolNode {
    /// Whether the author has published a version that is `wanted`, waiting
    /// up to `patience` for their versions to arrive.
    async fn published(&self, patience: Duration, wanted: impl Fn(&Version) -> bool) -> bool {
        let published = async {
            let mut versions = std::pin::pin!(self.store().watch_versions());
            while let Some(arrived) = versions.next().await {
                if arrived.is_ok_and(|versions| versions.iter().any(&wanted)) {
                    return true;
                }
            }
            false
        };
        let waited = tokio::time::timeout(patience, published).await;
        waited.unwrap_or(false)
    }

    /// Waits, up to `patience`, until the author has published a version
    /// with the rules of the bundle this device runs, so it can write.
    pub async fn until_writable(&self, patience: Duration) {
        let rules = self.store().tool().rules_hash();
        // Nobody's tool has no versions to wait for.
        if self.store().tool().origin().is_some() {
            self.published(patience, |version| version.rules == rules)
                .await;
        }
    }

    /// Whether the tool's author has published the bundle with this hash,
    /// waiting up to `patience` for their versions to arrive.
    pub async fn pins(&self, bundle: &str, patience: Duration) -> bool {
        self.published(patience, |version| version.bundle == bundle)
            .await
    }

    /// Publishes `next` as the tool's newest version, as its author: keeps
    /// its zip, hands it to where others fetch it if the tool is `shared`,
    /// and publishes the version that pins it, saying which change request
    /// it takes in if it does. Gives the hash of the zip.
    pub async fn publish_bundle(
        &self,
        next: &Tool,
        shared: bool,
        accepts: Option<&str>,
    ) -> Result<String, ToolNodeError> {
        let zip = next
            .bundle()
            .to_zip()
            .map_err(|error| ToolNodeError::Bundles(error.to_string()))?;
        let rules = next.rules_hash().to_string();
        // Checked before anything leaves the device.
        self.store().prepare_version(
            &self.author(),
            &Version {
                hash: String::new(),
                bundle: blake3::hash(&zip).to_hex().to_string(),
                rules: rules.clone(),
                accepts: accepts.map(str::to_string),
            },
        )?;
        let bundle = self
            .bundles
            .keep(&zip)
            .await
            .map_err(ToolNodeError::Bundles)?;
        if shared {
            self.bundles
                .share(zip)
                .await
                .map_err(ToolNodeError::Bundles)?;
        }
        self.publish_version_accepting(&bundle, &rules, accepts)
            .await?;
        Ok(bundle)
    }

    /// Looks at the versions the author published and, if the newest does
    /// not pin the zip this device runs, fetches the one it pins and checks
    /// it: it must be that zip, the same tool, with the rules the version
    /// names, and carry the rules of every version before it.
    pub async fn update(&self, running: &str) -> Result<Update, ToolNodeError> {
        let versions = self.store().versions()?;
        let Some(newest) = versions.last() else {
            return Ok(Update::UpToDate);
        };
        if newest.bundle == running {
            return Ok(Update::UpToDate);
        }
        let refuse = |reason: String| {
            self.refused().insert(newest.hash.clone());
            Ok(Update::Refused(reason))
        };
        if self.refuses(&newest.hash) {
            return Ok(Update::Refused("it was refused before".to_string()));
        }
        let zip = match self.bundles.fetch(&newest.bundle).await {
            Ok(zip) => zip,
            Err(error) => return Ok(Update::Later(error)),
        };
        // Whoever the zip came from, it must be the one named.
        if blake3::hash(&zip).to_hex().as_str() != newest.bundle {
            return Ok(Update::Later(
                "the zip that arrived is not the one the version names".to_string(),
            ));
        }
        // The author pinned exactly this zip: what is wrong with it is
        // theirs.
        let compiled = tokio::task::spawn_blocking(move || {
            let tool = ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)
                .map_err(|error| error.to_string())?
                .compile()
                .map_err(|error| error.to_string())?;
            let rezipped = tool.bundle().hash().map_err(|error| error.to_string())?;
            Ok::<_, String>((tool, rezipped))
        })
        .await
        .map_err(|error| ToolNodeError::Bundles(error.to_string()))?;
        let tool = match compiled {
            // Every device zips a tool's files the same way, so the hash of
            // what it keeps is the one the version names.
            Ok((_, rezipped)) if rezipped != newest.bundle => {
                return refuse("its zip is not written the way tools' zips are".to_string());
            }
            Ok((tool, _)) => tool,
            Err(reason) => return refuse(reason),
        };
        if let Err(reason) = sound(&tool, self.store().tool(), newest, &versions) {
            return refuse(reason);
        }
        Ok(Update::Ready {
            tool: Arc::new(tool),
            bundle: newest.bundle.clone(),
        })
    }

    /// Whether this device refused the version with this hash since the node
    /// was opened.
    pub fn refuses(&self, version: &str) -> bool {
        self.refused().contains(version)
    }

    fn refused(&self) -> std::sync::MutexGuard<'_, std::collections::HashSet<String>> {
        self.refused
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Looks for a newer version than the zip this device runs each time one
    /// of the author's arrives, until the node closes, and tells `on_update`
    /// when one is ready or refused.
    pub async fn watch_updates(
        self: &Arc<Self>,
        running: String,
        on_update: impl Fn(Update) + Send + Sync + 'static,
    ) {
        let node: Weak<ToolNode> = Arc::downgrade(self);
        let versions = self.store().watch_versions();
        let watching = tokio::spawn(async move {
            let mut versions = std::pin::pin!(versions);
            while versions.next().await.is_some() {
                let Some(node) = node.upgrade() else {
                    return;
                };
                match node.update(&running).await {
                    Ok(Update::UpToDate) => {}
                    Ok(Update::Later(reason)) => {
                        eprintln!("A newer version will be fetched later: {reason}");
                    }
                    Ok(update) => on_update(update),
                    Err(error) => eprintln!("Could not look for a newer version: {error}"),
                }
            }
        });
        self.tasks.lock().await.push(watching);
    }
}

/// Whether the author `tool`'s origin names has published exactly this
/// bundle, for someone who does not have the tool yet: joins its network in
/// `dir` for as long as it takes the author's versions to arrive, up to
/// `patience`, and leaves nothing behind.
pub async fn published_by_its_author(
    tool: Arc<Tool>,
    credentials: Credentials,
    bundles: Arc<dyn Bundles>,
    dir: &Path,
    mailbox_url: Option<&str>,
    patience: Duration,
) -> Result<bool, ToolNodeError> {
    let bundle = tool
        .bundle()
        .hash()
        .map_err(|error| ToolNodeError::Bundles(error.to_string()))?;
    let published = async {
        let node = ToolNode::open(tool, credentials, bundles, dir).await?;
        if let Some(url) = mailbox_url {
            node.connect_mailbox(url).await;
        }
        let published = node.pins(&bundle, patience).await;
        node.close().await;
        Ok(published)
    }
    .await;
    // Whatever happened, nothing of it stays.
    let _ = std::fs::remove_dir_all(dir);
    published
}

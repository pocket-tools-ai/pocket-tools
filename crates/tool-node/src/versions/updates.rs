//! Moving along a tool's versions: when a device opens a tool, it checks
//! the bundle its author's newest version names, which arrives like any
//! blob an operation names, for the tool to move to. Since a file that did
//! not change keeps its hash, only the changed files travel.
//!
//! A version never moves or rewrites data: the tool's network stays the
//! same, every operation is still judged by the rules it was written under,
//! and each bundle carries the rules of the versions before it. So the worst
//! a version can do is read old data badly, which the next one can put
//! right.

use std::{sync::Arc, time::Duration};

use tokio::sync::broadcast::error::RecvError;
use tool::{BundleHash, Problem, Tool, ToolError};
use tool_store::{StoreEvent, Version};

use super::VersionsTopic;
use crate::{NodeEvent, ToolNode, ToolNodeConfig, ToolNodeError};

/// Where a device stands with the author's newest version.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// It runs it.
    UpToDate,
    /// Arrived and checked: the tool it makes, what it is called, and its
    /// bundle.
    Ready {
        tool: Arc<Tool>,
        name: String,
        bundle: BundleHash,
    },
    /// Its bundle has not arrived yet: not the author's doing.
    Later,
    /// Not a version this device can move to: it stays on the one it has,
    /// and looks again the next time.
    Refused(Unsound),
}

#[derive(thiserror::Error, Clone, Debug, PartialEq)]
pub enum Unsound {
    #[error("its files are not a tool that works: {0:?}")]
    NotATool(Vec<Problem>),
    #[error("its bundle is another tool's")]
    AnotherTools,
    #[error("its bundle does not list its files as the app does")]
    NotAsTheAppListsIt,
    #[error("its rules are not the ones it names")]
    NotTheRulesItNames,
    #[error("it does not carry the rules of the versions before it")]
    DropsEarlierRules,
}

/// `versions` are all the author published up to `newest`, which names
/// `tool`.
fn sound(
    tool: &Tool,
    current: &Tool,
    newest: &Version,
    versions: &[Version],
) -> Result<(), Unsound> {
    if tool.genesis() != current.genesis() {
        return Err(Unsound::AnotherTools);
    }
    // A list that names a file twice would have the checks look at one and
    // the person be shown the other.
    if tool.bundle().hash() != newest.bundle {
        return Err(Unsound::NotAsTheAppListsIt);
    }
    if tool.rules_hash() != newest.rules {
        return Err(Unsound::NotTheRulesItNames);
    }
    // Everything written so far keeps the rules it is judged by.
    if versions
        .iter()
        .any(|version| tool.rules(&version.rules).is_none())
    {
        return Err(Unsound::DropsEarlierRules);
    }
    Ok(())
}

impl VersionsTopic {
    /// Looks at the versions the author published and, if the newest does
    /// not name the bundle this device runs, checks the one it names, once
    /// it has arrived: the same tool, with the rules the version names,
    /// carrying the rules of every version before it.
    pub async fn update(&self, running: BundleHash) -> Result<Update, ToolNodeError> {
        let versions = self.list_versions()?;
        let Some(newest) = versions.last() else {
            return Ok(Update::UpToDate);
        };
        if newest.bundle == running {
            return Ok(Update::UpToDate);
        }
        let bundle = self
            .blobs
            .read_bundle(newest.bundle)
            .await
            .map_err(ToolNodeError::blobs)?;
        let Some(bundle) = bundle else {
            return Ok(Update::Later);
        };
        // The author named exactly these files: what is wrong with them is
        // theirs.
        let compiled = tokio::task::spawn_blocking(move || bundle.compile())
            .await
            .map_err(ToolNodeError::blobs)?;
        let tool = match compiled {
            Ok(tool) => tool,
            Err(ToolError(problems)) => return Ok(Update::Refused(Unsound::NotATool(problems))),
        };
        if let Err(unsound) = sound(&tool, self.store.tool(), newest, &versions) {
            return Ok(Update::Refused(unsound));
        }
        Ok(Update::Ready {
            tool: Arc::new(tool),
            name: newest.name.clone(),
            bundle: newest.bundle,
        })
    }
}

impl ToolNode {
    /// What the author the tool's genesis names called it in the newest
    /// version that is exactly this bundle; nothing if they published none.
    /// Waits for the author's versions to arrive, up to `patience`.
    pub async fn published_by_its_author(
        &self,
        bundle: BundleHash,
        patience: Duration,
    ) -> Option<String> {
        // Listening before the first read, so a version that arrives in
        // between is not missed.
        let mut events = self.events();
        let arrived = async {
            loop {
                let versions = self.versions().list_versions().unwrap_or_default();
                let mut newest_first = versions.into_iter().rev();
                if let Some(version) = newest_first.find(|version| version.bundle == bundle) {
                    return Some(version.name);
                }
                loop {
                    match events.recv().await {
                        // One was published, or may have been unheard: they
                        // are read again.
                        Ok(NodeEvent::Store(StoreEvent::VersionPublished(_)))
                        | Err(RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(RecvError::Closed) => return None,
                    }
                }
            }
        };
        tokio::time::timeout(patience, arrived).await.ok().flatten()
    }
}

/// What the author the tool's genesis names called this bundle, if they
/// published exactly it, for someone who does not have the tool yet: joins its
/// network in `passing.dir` for as long as it takes the author's versions to
/// arrive, up to `patience`, and leaves nothing behind.
pub async fn published_by_its_author(
    passing: ToolNodeConfig,
    patience: Duration,
) -> Result<Option<String>, ToolNodeError> {
    let bundle = passing.tool.bundle().hash();
    let network = passing.tool.network_id();
    let (blobs, dir) = (passing.blobs.clone(), passing.dir.clone());
    let published = async {
        let node = ToolNode::open(passing).await?;
        let published = node.published_by_its_author(bundle, patience).await;
        node.close().await;
        Ok(published)
    }
    .await;
    // Whatever happened, nothing of it stays.
    let _ = blobs.forget_tool(network).await;
    let _ = std::fs::remove_dir_all(dir);
    published
}

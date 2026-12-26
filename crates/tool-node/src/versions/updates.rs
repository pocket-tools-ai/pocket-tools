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

use super::{VersionsTopic, compile};
use crate::{NodeEvent, ToolNode, ToolNodeConfig, ToolNodeError};

/// Where a device stands with the author's newest version.
#[derive(Clone, Debug, PartialEq)]
pub enum NewestVersionCheck {
    /// It runs it.
    UpToDate,
    /// Arrived and checked: the tool it makes, and its bundle.
    Ready { tool: Arc<Tool>, bundle: BundleHash },
    /// Its bundle has not arrived yet: not the author's doing.
    BundleNotArrivedYet,
    /// Not a version this device can move to: it stays on the one it has,
    /// and looks again the next time.
    Refused(WhyVersionIsRefused),
}

#[derive(thiserror::Error, Clone, Debug, PartialEq)]
pub enum WhyVersionIsRefused {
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
fn check_version_is_sound(
    tool: &Tool,
    current: &Tool,
    newest: &Version,
    versions: &[Version],
) -> Result<(), WhyVersionIsRefused> {
    if tool.genesis() != current.genesis() {
        return Err(WhyVersionIsRefused::AnotherTools);
    }
    // A list that names a file twice would have the checks look at one and
    // the person be shown the other.
    if tool.bundle().hash() != newest.bundle {
        return Err(WhyVersionIsRefused::NotAsTheAppListsIt);
    }
    if tool.rules_hash() != newest.rules {
        return Err(WhyVersionIsRefused::NotTheRulesItNames);
    }
    // Everything written so far keeps the rules it is judged by.
    if versions
        .iter()
        .any(|version| tool.rules(&version.rules).is_none())
    {
        return Err(WhyVersionIsRefused::DropsEarlierRules);
    }
    Ok(())
}

impl VersionsTopic {
    /// Looks at the versions the author published and, if the newest does
    /// not name the bundle this device runs, checks the one it names, once
    /// it has arrived: the same tool, with the rules the version names,
    /// carrying the rules of every version before it.
    pub async fn check_newest_version(
        &self,
        running: BundleHash,
    ) -> Result<NewestVersionCheck, ToolNodeError> {
        let versions = self.list_versions()?;
        let Some(newest) = versions.last() else {
            return Ok(NewestVersionCheck::UpToDate);
        };
        if newest.bundle == running {
            return Ok(NewestVersionCheck::UpToDate);
        }
        let bundle = self
            .blobs
            .read_bundle(newest.bundle)
            .await
            .map_err(ToolNodeError::blobs)?;
        let Some(bundle) = bundle else {
            return Ok(NewestVersionCheck::BundleNotArrivedYet);
        };
        // The author named exactly these files: what is wrong with them is
        // theirs.
        let tool = match compile(bundle).await? {
            Ok(tool) => tool,
            Err(ToolError(problems)) => {
                return Ok(NewestVersionCheck::Refused(WhyVersionIsRefused::NotATool(
                    problems,
                )));
            }
        };
        if let Err(unsound) = check_version_is_sound(&tool, self.store.tool(), newest, &versions) {
            return Ok(NewestVersionCheck::Refused(unsound));
        }
        Ok(NewestVersionCheck::Ready {
            tool: Arc::new(tool),
            bundle: newest.bundle,
        })
    }
}

impl ToolNode {
    /// Whether the author the tool's genesis names has published exactly
    /// this bundle: waits for the author's versions to arrive, up to
    /// `patience`.
    pub async fn wait_until_author_published_bundle(
        &self,
        bundle: BundleHash,
        patience: Duration,
    ) -> bool {
        // Listening before the first read, so a version that arrives in
        // between is not missed.
        let mut events = self.events();
        let arrived = async {
            loop {
                let versions = self.versions().list_versions();
                if versions.is_ok_and(|versions| versions.iter().any(|v| v.bundle == bundle)) {
                    return true;
                }
                loop {
                    match events.recv().await {
                        // One was published, or may have been unheard: they
                        // are read again.
                        Ok(NodeEvent::Store(StoreEvent::VersionPublished(_)))
                        | Err(RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(RecvError::Closed) => return false,
                    }
                }
            }
        };
        tokio::time::timeout(patience, arrived)
            .await
            .unwrap_or(false)
    }
}

/// Whether the author the tool's genesis names has published exactly this
/// bundle, for someone who does not have the tool yet: joins its network in
/// `passing.dir` for as long as it takes the author's versions to arrive, up
/// to `patience`, and leaves nothing behind.
pub async fn check_author_published_in_temporary_node(
    temporary_node: ToolNodeConfig,
    patience: Duration,
) -> Result<bool, ToolNodeError> {
    let bundle = temporary_node.tool.bundle().hash();
    let network = temporary_node.tool.network_id();
    let (blobs, dir) = (temporary_node.blobs.clone(), temporary_node.dir.clone());
    let published = async {
        let node = ToolNode::open(temporary_node).await?;
        let published = node
            .wait_until_author_published_bundle(bundle, patience)
            .await;
        node.close().await;
        Ok(published)
    }
    .await;
    // Whatever happened, nothing of it stays.
    let _ = blobs.forget_tool(network).await;
    let _ = std::fs::remove_dir_all(dir);
    published
}

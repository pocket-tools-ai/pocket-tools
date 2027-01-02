//! A version never moves or rewrites data: every operation is still judged by the
//! rules it was written under, which each later bundle carries. So the worst a
//! version can do is read old data badly, which the next one can put right.

use std::{sync::Arc, time::Duration};

use tokio::sync::broadcast::error::RecvError;
use tool::{BundleHash, Problem, RulesHash, Tool, ToolError};
use tool_store::{StoreError, StoreEvent, Version};

use super::{VersionsTopic, compile};
use crate::{NodeEvent, ToolNode, ToolNodeConfig, ToolNodeError};

#[derive(Clone, Debug, PartialEq)]
pub enum NewestVersionCheck {
    UpToDate,
    Ready { tool: Arc<Tool>, bundle: BundleHash },
    BundleNotArrivedYet,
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

fn check_version_is_sound(
    tool: &Tool,
    current: &Tool,
    version: &Version,
    rules_before: &[RulesHash],
) -> Result<(), WhyVersionIsRefused> {
    if tool.genesis() != current.genesis() {
        return Err(WhyVersionIsRefused::AnotherTools);
    }
    // A list that names a file twice would have the checks look at one and
    // the person be shown the other.
    if tool.bundle().hash() != version.bundle {
        return Err(WhyVersionIsRefused::NotAsTheAppListsIt);
    }
    if tool.rules_hash() != version.rules {
        return Err(WhyVersionIsRefused::NotTheRulesItNames);
    }
    // Operations written so far keep the rules they are judged by.
    if rules_before
        .iter()
        .any(|earlier| tool.rules(earlier).is_none())
    {
        return Err(WhyVersionIsRefused::DropsEarlierRules);
    }
    Ok(())
}

impl VersionsTopic {
    /// Only one made from `running`: one published at the same time waits until an
    /// author merges both. None when `running` is the newest.
    pub fn newest_version_from(&self, running: BundleHash) -> Result<Option<Version>, StoreError> {
        let main = self.main_history()?;
        let is_published = main.iter().any(|one| one.version.bundle == running);
        let newest = if is_published {
            main.newest_from(running)
        } else {
            main.newest().first().copied()
        };
        Ok(newest.map(|newest| newest.version.clone()))
    }

    pub async fn check_newest_version(
        &self,
        running: BundleHash,
    ) -> Result<NewestVersionCheck, ToolNodeError> {
        match self.newest_version_from(running)? {
            Some(newest) => self.check_version(&newest).await,
            None => Ok(NewestVersionCheck::UpToDate),
        }
    }

    pub async fn check_version(
        &self,
        version: &Version,
    ) -> Result<NewestVersionCheck, ToolNodeError> {
        let bundle = self
            .blobs
            .read_bundle(version.bundle)
            .await
            .map_err(ToolNodeError::blobs)?;
        let Some(bundle) = bundle else {
            return Ok(NewestVersionCheck::BundleNotArrivedYet);
        };
        let main = self.main_history()?;
        let before = main.before(&version.hash());
        let rules_before: Vec<RulesHash> = main
            .iter()
            .filter(|one| before.contains(&one.version.hash()))
            .map(|one| one.version.rules)
            .collect();
        // An author named exactly these files, so what is wrong with them is
        // theirs.
        let tool = match compile(bundle).await? {
            Ok(tool) => tool,
            Err(ToolError(problems)) => {
                return Ok(NewestVersionCheck::Refused(WhyVersionIsRefused::NotATool(
                    problems,
                )));
            }
        };
        if let Err(unsound) =
            check_version_is_sound(&tool, self.store.tool(), version, &rules_before)
        {
            return Ok(NewestVersionCheck::Refused(unsound));
        }
        Ok(NewestVersionCheck::Ready {
            tool: Arc::new(tool),
            bundle: version.bundle,
        })
    }
}

impl ToolNode {
    pub async fn wait_until_author_published_bundle(
        &self,
        bundle: BundleHash,
        timeout: Duration,
    ) -> bool {
        self.wait_until_versions(timeout, |versions| {
            versions.iter().any(|version| version.bundle == bundle)
        })
        .await
    }

    pub async fn wait_until_author_published_any_version(&self, timeout: Duration) -> bool {
        self.wait_until_versions(timeout, |versions| !versions.is_empty())
            .await
    }

    async fn wait_until_versions(
        &self,
        timeout: Duration,
        are_enough: impl Fn(&[Version]) -> bool,
    ) -> bool {
        // Listening before the first read, so nothing in between is missed.
        let mut events = self.events();
        let arrived = async {
            loop {
                let versions = self.versions().list_versions();
                if versions.is_ok_and(|versions| are_enough(&versions)) {
                    return true;
                }
                loop {
                    match events.recv().await {
                        Ok(NodeEvent::Store(StoreEvent::VersionPublished(_)))
                        | Err(RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(RecvError::Closed) => return false,
                    }
                }
            }
        };
        tokio::time::timeout(timeout, arrived)
            .await
            .unwrap_or(false)
    }
}

/// For someone who does not have the tool yet. Leaves nothing behind.
pub async fn check_author_published_in_temporary_node(
    temporary_node: ToolNodeConfig,
    timeout: Duration,
) -> Result<bool, ToolNodeError> {
    let bundle = temporary_node.tool.bundle().hash();
    let network_id = temporary_node.tool.network_id();
    let (blobs, dir) = (temporary_node.blobs.clone(), temporary_node.dir.clone());
    let published = async {
        let node = ToolNode::open(temporary_node).await?;
        let published = node
            .wait_until_author_published_bundle(bundle, timeout)
            .await;
        node.close().await;
        Ok(published)
    }
    .await;
    let _ = blobs.forget_network(network_id).await;
    let _ = std::fs::remove_dir_all(dir);
    published
}

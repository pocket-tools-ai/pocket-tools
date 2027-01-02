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
    /// Those who have by then.
    async fn wait_until_authors_say_who_they_are(
        &self,
        timeout: Duration,
    ) -> Result<Vec<PublishedBy>, ToolNodeError> {
        // Listening before the first read, so nothing in between is missed.
        let (mut events, mut avatars) = (self.events(), self.blobs().arrived());
        let all_said = async {
            while !self.versions().is_known_who_all_authors_are().await? {
                tokio::select! {
                    event = events.recv() => if let Err(RecvError::Closed) = event { break },
                    avatar = avatars.recv() => if let Err(RecvError::Closed) = avatar { break },
                }
            }
            Ok::<_, StoreError>(())
        };
        if let Ok(known) = tokio::time::timeout(timeout, all_said).await {
            known?;
        }
        let mut by = Vec::new();
        for author in self.versions().list_authors().await? {
            let Some(name) = author.name else { continue };
            let avatar_jpeg = match author.avatar {
                Some(avatar) => self.blobs().blobs_of_every_tool().read(&avatar).await,
                None => None,
            };
            by.push(PublishedBy { name, avatar_jpeg });
        }
        Ok(by)
    }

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

/// One of a tool's authors, for someone who does not have it yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedBy {
    pub name: String,
    pub avatar_jpeg: Option<Vec<u8>>,
}

/// Said right after what they publish, and nobody waits longer for it: one from
/// before authors said who they are never does.
const WHO_TIMEOUT: Duration = Duration::from_secs(2);

/// For someone who does not have the tool yet. None if none of its authors
/// published it. Leaves nothing behind.
pub async fn look_at_published_in_temporary_node(
    temporary_node: ToolNodeConfig,
    timeout: Duration,
) -> Result<Option<Vec<PublishedBy>>, ToolNodeError> {
    let bundle = temporary_node.tool.bundle().hash();
    let network_id = temporary_node.tool.network_id();
    let (blobs, dir) = (temporary_node.blobs.clone(), temporary_node.dir.clone());
    let published = async {
        let node = ToolNode::open(temporary_node).await?;
        let published = node
            .wait_until_author_published_bundle(bundle, timeout)
            .await;
        let by = if published {
            Some(node.wait_until_authors_say_who_they_are(WHO_TIMEOUT).await)
        } else {
            None
        };
        node.close().await;
        by.transpose()
    }
    .await;
    let _ = blobs.forget_network(network_id).await;
    let _ = std::fs::remove_dir_all(dir);
    published
}

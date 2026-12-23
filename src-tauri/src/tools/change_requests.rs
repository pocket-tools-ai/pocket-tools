//! Change requests as this device knows them. A tool's network hears of
//! requests and of the author's answers while it runs: while the tool is
//! open, and during a catch-up, which opens every tool's network for a
//! moment. What each of them last heard is kept until it hears more.
//!
//! The author tries a request in the tool editor, on a draft that is the
//! request brought onto the newest version, and accepts it, as the author
//! changed it or not, or declines it.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use futures::StreamExt;
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;
use tool::{BundleHash, NetworkId, OpHash, Tool, ToolBundle, is_kept_by_the_app};
use tool_node::ToolNode;
use tool_store::{ChangeRequest, RequestState, Version};

use super::{Tools, ToolsError, off_the_runtime, versions::next_version};

/// How long a catch-up keeps each tool's network open, for the relay to
/// hand over what it holds.
const CATCH_UP: Duration = Duration::from_secs(10);
/// How many networks a catch-up opens at once.
const CATCHING_UP_AT_ONCE: usize = 3;
/// How long opening a change request waits for its bundle to arrive.
const BUNDLE_TIMEOUT: Duration = Duration::from_secs(30);

/// What a tool's network last said about its versions and change requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Heard {
    pub(super) versions: Vec<Version>,
    requests: Vec<ChangeRequest>,
    /// Which files a request touches shows once the list of its bundle's
    /// files is on this device.
    arrived: HashSet<BundleHash>,
}

/// A change request's bundle and the bundle of the version it was made on.
#[derive(Clone, Debug)]
pub struct RequestBundles {
    pub base: ToolBundle,
    pub requested: ToolBundle,
    /// What the tool was called in that version, and what the request would
    /// have it called.
    pub base_name: String,
    pub requested_name: String,
}

/// A tool's change requests, as this device is concerned with them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolChangeRequests {
    /// For the author: the requests waiting for an answer, newest first.
    pub waiting: Vec<ChangeRequestInfo>,
    /// For anyone else: the newest they asked for.
    pub mine: Option<ChangeRequestInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    pub state: RequestState,
    /// What it would have the tool called, if not as in the version it was
    /// made on.
    pub renames_to: Option<String>,
    /// It changes the rules of the version it was made on.
    pub changes_rules: bool,
    /// Made on an older version than the newest.
    pub outdated: bool,
    /// The files it adds, changes or removes from the version it was made
    /// on, once its bundle is on this device. What it says it changes, it
    /// doesn't say: the author's coding agent tells them, from its files.
    pub touches: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub hash: OpHash,
    /// The one this device runs.
    pub running: bool,
    /// The change request it takes in, if it does.
    pub accepts: Option<OpHash>,
}

impl Tools {
    async fn info(&self, request: &ChangeRequest, versions: &[Version]) -> ChangeRequestInfo {
        let base = versions
            .iter()
            .find(|version| version.hash == request.based_on);
        let touches = match base {
            Some(base) => self.touched(base.bundle, request.bundle).await,
            None => None,
        };
        ChangeRequestInfo {
            hash: request.hash,
            timestamp: request.timestamp,
            state: request.state,
            renames_to: base
                .filter(|base| base.name != request.name)
                .map(|_| request.name.clone()),
            changes_rules: base.is_some_and(|base| base.rules != request.rules),
            outdated: versions
                .last()
                .is_some_and(|newest| newest.hash != request.based_on),
            touches,
        }
    }

    /// The files whose contents differ between two bundles, the app's own
    /// left out, once both lists of files are on this device.
    async fn touched(&self, base: BundleHash, requested: BundleHash) -> Option<Vec<String>> {
        let files = async |bundle| -> Option<BTreeMap<String, iroh_blobs::Hash>> {
            let collection = self.blobs.bundle_files(bundle).await?;
            Some(collection.iter().cloned().collect())
        };
        let (base, requested) = (files(base).await?, files(requested).await?);
        let paths: BTreeSet<&String> = base.keys().chain(requested.keys()).collect();
        Some(
            paths
                .into_iter()
                .filter(|path| !is_kept_by_the_app(path))
                .filter(|path| base.get(*path) != requested.get(*path))
                .cloned()
                .collect(),
        )
    }

    /// Keeps what `node` has now of the tool's versions and change
    /// requests: it is heard again as blobs arrive, so a request's files
    /// show once its bundle is here.
    pub(super) async fn hear_versions(
        &self,
        node: &ToolNode,
    ) -> Result<(), tool_store::StoreError> {
        let versions = node.versions().list_versions()?;
        let requests = node.versions().list_change_requests()?;
        let tool_id = node.tool().network_id();
        let mut arrived = HashSet::new();
        for request in &requests {
            if self.blobs.bundle_files(request.bundle).await.is_some() {
                arrived.insert(request.bundle);
            }
        }
        let heard = Heard {
            versions,
            requests,
            arrived,
        };
        self.versions_heard
            .send_if_modified(|all| all.insert(tool_id, heard.clone()).as_ref() != Some(&heard));
        Ok(())
    }

    /// The tool's change requests as this device is concerned with them,
    /// as its network last said.
    pub async fn tool_change_requests(
        &self,
        tool_id: NetworkId,
    ) -> Result<ToolChangeRequests, ToolsError> {
        let me = self.me()?;
        let tool = self.get(tool_id).await?;
        let is_author = self.is_author(&tool)?;
        let heard = self.versions_heard.borrow().get(&tool_id).cloned();
        let mut requests = ToolChangeRequests::default();
        let Some(Heard {
            versions,
            requests: asked,
            ..
        }) = heard
        else {
            return Ok(requests);
        };
        let newest_first = asked.iter().rev();
        if is_author {
            let waiting = newest_first.filter(|request| request.state == RequestState::Waiting);
            for request in waiting {
                requests.waiting.push(self.info(request, &versions).await);
            }
        } else if let Some(mine) = newest_first.clone().find(|request| request.author == me) {
            requests.mine = Some(self.info(mine, &versions).await);
        }
        Ok(requests)
    }

    /// The tool's versions as its network last said, newest first.
    pub fn tool_versions(&self, tool_id: NetworkId) -> Result<Vec<VersionInfo>, ToolsError> {
        let record = self.record(tool_id)?;
        let heard = self.versions_heard.borrow();
        let versions = heard.get(&tool_id).map(|heard| &heard.versions[..]);
        let versions = versions.unwrap_or_default();
        // A version that only renames the tool has the bundle of the one
        // before.
        let running = versions
            .iter()
            .rev()
            .find(|version| version.bundle == record.bundle_hash && version.name == record.name);
        let running = running.map(|version| version.hash);
        Ok(versions
            .iter()
            .rev()
            .map(|version| VersionInfo {
                hash: version.hash,
                running: Some(version.hash) == running,
                accepts: version.accepts,
            })
            .collect())
    }

    /// Opens every tool's network for a moment, a few at a time, so that
    /// change requests and their answers come in from the relay. One
    /// catch-up at a time: asking for another meanwhile does nothing.
    pub async fn catch_up(&self) {
        if self.catching_up.swap(true, Ordering::SeqCst) {
            return;
        }
        futures::stream::iter(self.recorded())
            .for_each_concurrent(CATCHING_UP_AT_ONCE, |record| async move {
                let tool_id = record.network_id;
                let Ok(tool) = self.get(tool_id).await else {
                    return;
                };
                let held = self.with_node(tool, async |_| tokio::time::sleep(CATCH_UP).await);
                if let Err(error) = held.await {
                    log::warn!("Could not catch up on {tool_id}: {error}");
                }
            })
            .await;
        self.catching_up.store(false, Ordering::SeqCst);
    }

    /// What the author tries a waiting change request with: its bundle and
    /// the version it was made on. Waits for the request's bundle to arrive,
    /// and refuses one whose rules are not the ones it names.
    pub async fn change_request_bundles(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
    ) -> Result<RequestBundles, ToolsError> {
        let current = self.get(tool_id).await?;
        let (versions, request) = self.waiting_request(&current, change_request).await?;
        let requested = self.bundle_arrived(&current, request.bundle).await?;
        let checked = {
            let as_asked = requested.clone();
            off_the_runtime(move || Ok(as_asked.compile()?)).await?
        };
        // What is tried is what was compiled, so how its bundle lists its files
        // doesn't matter: accepting it lists them anew.
        if checked.rules_hash() != request.rules {
            return Err(ToolsError::Refused(
                "this change is not what it says: its rules are not the ones it names".to_string(),
            ));
        }
        let base = versions
            .iter()
            .find(|version| version.hash == request.based_on)
            .ok_or_else(|| {
                ToolsError::Refused("the version it was made on is unknown".to_string())
            })?;
        let base_name = base.name.clone();
        let base = self.bundle_arrived(&current, base.bundle).await?;
        Ok(RequestBundles {
            base,
            requested,
            base_name,
            requested_name: request.name,
        })
    }

    /// Takes a waiting change request in, as the tool's author: `files`,
    /// called `name`, the request as the author tried and maybe changed it,
    /// become the tool's newest version, for everyone. Gives the version's
    /// bundle hash.
    pub async fn accept_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
        name: String,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let current = self.get(tool_id).await?;
        self.waiting_request(&current, change_request).await?;
        let next = next_version(files, &name, &current, &record).await?;
        self.publish_next(record, &current, next, name, Some(change_request))
            .await
    }

    /// Turns a waiting change request down, as the tool's author.
    pub async fn decline_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
    ) -> Result<(), ToolsError> {
        let current = self.get(tool_id).await?;
        self.waiting_request(&current, change_request).await?;
        self.with_node(current, async |node| {
            node.versions()
                .decline_change_request(change_request)
                .await?;
            self.hear_versions(node).await?;
            Ok::<_, ToolsError>(())
        })
        .await?
    }

    /// The tool's versions and the waiting request with this hash, for its
    /// author alone.
    async fn waiting_request(
        &self,
        tool: &Arc<Tool>,
        change_request: OpHash,
    ) -> Result<(Vec<Version>, ChangeRequest), ToolsError> {
        if !self.is_author(tool)? {
            return Err(ToolsError::Refused(
                "only the tool's author answers changes asked for it".to_string(),
            ));
        }
        let (versions, requests) = self
            .with_node(tool.clone(), async |node| {
                Ok::<_, tool_store::StoreError>((
                    node.versions().list_versions()?,
                    node.versions().list_change_requests()?,
                ))
            })
            .await??;
        let request = requests
            .into_iter()
            .find(|request| {
                request.hash == change_request && request.state == RequestState::Waiting
            })
            .ok_or_else(|| {
                ToolsError::Refused("that change is not waiting for an answer".to_string())
            })?;
        Ok((versions, request))
    }

    /// The files of a bundle a version or a request names, once they are on
    /// this device: the tool's node fetches them as the operation arrives,
    /// from whoever wrote it or from the relay.
    async fn bundle_arrived(
        &self,
        tool: &Arc<Tool>,
        bundle: BundleHash,
    ) -> Result<ToolBundle, ToolsError> {
        let arrived = self
            .with_node(tool.clone(), async |node| {
                // Listening before the first read, so nothing in between
                // is missed.
                let mut arrivals = node.blobs().arrived();
                let waiting = async {
                    loop {
                        if let Ok(Some(files)) = node.blobs().device().read_bundle(bundle).await {
                            return files;
                        }
                        if let Err(RecvError::Closed) = arrivals.recv().await {
                            std::future::pending::<()>().await;
                        }
                    }
                };
                tokio::time::timeout(BUNDLE_TIMEOUT, waiting).await.ok()
            })
            .await?;
        arrived.ok_or_else(|| {
            ToolsError::Refused("the change has not arrived yet: try again in a moment".to_string())
        })
    }
}

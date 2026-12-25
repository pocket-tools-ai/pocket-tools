//! Change requests as this device knows them. A tool's network hears of
//! requests and of the author's answers while it runs: while the tool is
//! open, and during a catch-up, which opens every tool's network for a
//! moment. What this device knows of each is kept until more arrives.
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
use tool::{BundleHash, NetworkId, OpHash, Tool, ToolBundle, VersionHash, is_kept_by_the_app};
use tool_node::ToolNode;
use tool_store::{ChangeRequest, RequestState, Version};

use super::{ToolsRuntime, ToolsRuntimeError, run_blocking, versions::next_version};

/// How long a catch-up keeps each tool's network open, for the relay to
/// hand over what it holds.
const CATCH_UP: Duration = Duration::from_secs(10);
/// How many networks a catch-up opens at once.
const CATCHING_UP_AT_ONCE: usize = 3;
/// How long opening a change request waits for its bundle to arrive.
const BUNDLE_TIMEOUT: Duration = Duration::from_secs(30);

/// The versions and change requests of a tool that this device knows of: read
/// from its versions topic while its network runs, and kept once it closes, so
/// that the interface can show them without opening it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KnownVersions {
    pub(super) versions: Vec<Version>,
    change_requests: Vec<ChangeRequest>,
    /// The bundles of the change requests that are on this device. Nothing
    /// reads them: one more makes this differ from before, which is how the
    /// interface is told that a request's files can be shown.
    arrived_bundles: HashSet<BundleHash>,
}

#[derive(Clone, Debug)]
pub struct RequestBundles {
    pub merge_base: ToolBundle,
    pub requested: ToolBundle,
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
    pub changes_rules: bool,
    /// The author has published other versions since it was made.
    pub is_behind_main: bool,
    /// Nothing until its bundle and the one it changes have arrived.
    pub changed_files: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub hash: VersionHash,
    /// The one this device runs.
    pub running: bool,
}

impl ToolsRuntime {
    async fn info(&self, request: &ChangeRequest, versions: &[Version]) -> ChangeRequestInfo {
        let ChangeRequest {
            merge_base,
            version: requested,
            ..
        } = request;
        ChangeRequestInfo {
            hash: request.hash,
            timestamp: request.timestamp,
            state: request.state,
            changes_rules: merge_base.rules != requested.rules,
            is_behind_main: versions.last().is_some_and(|newest| newest != merge_base),
            changed_files: self
                .changed_files_between(merge_base.bundle, requested.bundle)
                .await,
        }
    }

    /// The files whose contents differ between two bundles, the app's own
    /// left out, once both lists of files are on this device.
    async fn changed_files_between(
        &self,
        before: BundleHash,
        after: BundleHash,
    ) -> Option<Vec<String>> {
        let files = async |bundle| -> Option<BTreeMap<String, iroh_blobs::Hash>> {
            let collection = self.blobs.bundle_files(bundle).await?;
            Some(collection.iter().cloned().collect())
        };
        let (before, after) = (files(before).await?, files(after).await?);
        let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        Some(
            paths
                .into_iter()
                .filter(|path| !is_kept_by_the_app(path))
                .filter(|path| before.get(*path) != after.get(*path))
                .cloned()
                .collect(),
        )
    }

    /// Keeps what `node` has now of the tool's versions and change
    /// requests: they are read again as blobs arrive, so a request's files
    /// show once its bundle is here.
    pub(super) async fn refresh_known_versions(
        &self,
        node: &ToolNode,
    ) -> Result<(), tool_store::StoreError> {
        let versions = node.versions().list_versions()?;
        let change_requests = node.versions().list_change_requests()?;
        let tool_id = node.tool().network_id();
        let mut arrived_bundles = HashSet::new();
        for request in &change_requests {
            for bundle in [request.version.bundle, request.merge_base.bundle] {
                if self.blobs.bundle_files(bundle).await.is_some() {
                    arrived_bundles.insert(bundle);
                }
            }
        }
        let known = KnownVersions {
            versions,
            change_requests,
            arrived_bundles,
        };
        self.known_versions
            .send_if_modified(|all| all.insert(tool_id, known.clone()).as_ref() != Some(&known));
        Ok(())
    }

    /// The tool's change requests as this device is concerned with them,
    /// as its network last said.
    pub async fn tool_change_requests(
        &self,
        tool_id: NetworkId,
    ) -> Result<ToolChangeRequests, ToolsRuntimeError> {
        let me = self.me()?;
        let tool = self.get(tool_id).await?;
        let is_author = self.is_author(&tool)?;
        let known = self.known_versions.borrow().get(&tool_id).cloned();
        let mut requests = ToolChangeRequests::default();
        let Some(KnownVersions {
            versions,
            change_requests,
            ..
        }) = known
        else {
            return Ok(requests);
        };
        let newest_first = change_requests.iter().rev();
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
    pub fn tool_versions(&self, tool_id: NetworkId) -> Result<Vec<VersionInfo>, ToolsRuntimeError> {
        let running = self.record(tool_id)?.bundle_hash;
        let known_versions = self.known_versions.borrow();
        let versions = known_versions
            .get(&tool_id)
            .map(|known| &known.versions[..]);
        Ok(versions
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|version| VersionInfo {
                hash: version.hash(),
                running: version.bundle == running,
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
    ) -> Result<RequestBundles, ToolsRuntimeError> {
        let current = self.get(tool_id).await?;
        let request = self.waiting_request(&current, change_request).await?;
        let requested = self
            .bundle_arrived(&current, request.version.bundle)
            .await?;
        let checked = {
            let as_asked = requested.clone();
            run_blocking(move || Ok(as_asked.compile()?)).await?
        };
        if checked.rules_hash() != request.version.rules {
            return Err(ToolsRuntimeError::Refused(
                "this change is not what it says: its rules are not the ones it names".to_string(),
            ));
        }
        let merge_base = self
            .bundle_arrived(&current, request.merge_base.bundle)
            .await?;
        Ok(RequestBundles {
            merge_base,
            requested,
        })
    }

    /// Takes a waiting change request in, as the tool's author: `files`,
    /// the request as the author tried and maybe changed it, become the
    /// tool's newest version, for everyone. Gives the version's bundle hash.
    pub async fn accept_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let current = self.get(tool_id).await?;
        self.waiting_request(&current, change_request).await?;
        let next = next_version(files, &current, record.bundle_hash).await?;
        self.publish_next(record, &current, next, Some(change_request))
            .await
    }

    /// Turns a waiting change request down, as the tool's author.
    pub async fn decline_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let current = self.get(tool_id).await?;
        self.waiting_request(&current, change_request).await?;
        self.with_node(current, async |node| {
            node.versions()
                .decline_change_request(change_request)
                .await?;
            self.refresh_known_versions(node).await?;
            Ok::<_, ToolsRuntimeError>(())
        })
        .await?
    }

    /// The waiting request with this hash, for the tool's author alone.
    async fn waiting_request(
        &self,
        tool: &Arc<Tool>,
        change_request: OpHash,
    ) -> Result<ChangeRequest, ToolsRuntimeError> {
        if !self.is_author(tool)? {
            return Err(ToolsRuntimeError::Refused(
                "only the tool's author answers changes asked for it".to_string(),
            ));
        }
        let requests = self
            .with_node(tool.clone(), async |node| {
                node.versions().list_change_requests()
            })
            .await??;
        requests
            .into_iter()
            .find(|request| {
                request.hash == change_request && request.state == RequestState::Waiting
            })
            .ok_or_else(|| {
                ToolsRuntimeError::Refused("that change is not waiting for an answer".to_string())
            })
    }

    /// The files of a bundle a version or a request names, once they are on
    /// this device: the tool's node fetches them as the operation arrives,
    /// from whoever wrote it or from the relay.
    async fn bundle_arrived(
        &self,
        tool: &Arc<Tool>,
        bundle: BundleHash,
    ) -> Result<ToolBundle, ToolsRuntimeError> {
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
            ToolsRuntimeError::Refused(
                "the change has not arrived yet: try again in a moment".to_string(),
            )
        })
    }
}

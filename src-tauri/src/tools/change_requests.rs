//! Change requests as this device knows them. A tool's network hears of
//! requests and of the author's answers while it runs: while the tool is
//! open, and during a catch-up, which opens every tool's network for a
//! moment. Whatever any of them hears goes into one live list.
//!
//! The author tries a request in the tool editor, on a draft that is the
//! request brought onto the newest version, and accepts it, as the author
//! changed it or not, or declines it.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use futures::StreamExt;
use serde::Serialize;
use tool::{BundleHash, GENESIS_PATH, HISTORY_DIR, OpHash, Tool, ToolBundle};
use tool_node::{ChangeRequest, RequestState, ToolNode, Version};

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
    versions: Vec<Version>,
    requests: Vec<ChangeRequest>,
}

/// A change request's bundle and the bundle of the version it was made on.
#[derive(Clone, Debug)]
pub struct RequestBundles {
    pub base: ToolBundle,
    pub requested: ToolBundle,
}

/// A tool's change requests, as this device is concerned with them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolChangeRequests {
    /// This device made the tool: it answers requests, and asks for none.
    pub is_author: bool,
    /// For the author: the requests waiting for an answer, newest first.
    pub waiting: Vec<ChangeRequestInfo>,
    /// For anyone else: the newest they asked for.
    pub mine: Option<ChangeRequestInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    pub state: RequestState,
    /// It changes the rules of the version it was made on.
    pub changes_rules: bool,
    /// Made on an older version than the newest.
    pub outdated: bool,
    /// The files it adds, changes or removes from the version it was made
    /// on, once its bundle is on this device. What it says it changes, it
    /// doesn't say: the author's coding agent tells them, from its files.
    pub touches: Option<Vec<String>>,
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
                .filter(|path| **path != GENESIS_PATH && !path.starts_with(HISTORY_DIR))
                .filter(|path| base.get(*path) != requested.get(*path))
                .cloned()
                .collect(),
        )
    }

    /// Keeps the live list up to date with what `node` hears, until the
    /// task this gives is aborted, as its network closes.
    pub(super) fn listen_for_change_requests(
        &self,
        node: &Arc<ToolNode>,
    ) -> tokio::task::JoinHandle<()> {
        let tool_id = node.tool().network_id().to_string();
        // Listening before the first read, so nothing in between is missed.
        let mut events = node.versions().events();
        let node = node.clone();
        let list = self.change_requests.clone();
        let blobs = self.blobs.clone();
        tokio::spawn(async move {
            let mut awaited = HashSet::new();
            loop {
                let (Ok(versions), Ok(requests)) = (
                    node.versions().list_versions(),
                    node.versions().list_change_requests(),
                ) else {
                    return;
                };
                // Which files a request touches shows once its bundle is here:
                // the list is sent again then.
                for request in &requests {
                    if awaited.insert(request.bundle) && !blobs.has(request.bundle).await {
                        let (blobs, list, bundle) = (blobs.clone(), list.clone(), request.bundle);
                        tokio::spawn(async move {
                            let arriving = async {
                                while !blobs.has(bundle).await {
                                    tokio::time::sleep(Duration::from_millis(500)).await;
                                }
                            };
                            if tokio::time::timeout(BUNDLE_TIMEOUT, arriving).await.is_ok() {
                                list.send_modify(|_| {});
                            }
                        });
                    }
                }
                list.send_modify(|list| {
                    list.insert(tool_id.clone(), Heard { versions, requests });
                });
                // Whatever changed, or was missed, both are read again.
                if let Err(tokio::sync::broadcast::error::RecvError::Closed) = events.recv().await {
                    return;
                }
            }
        })
    }

    /// Every tool's change requests as this device is concerned with them,
    /// now and each time they or the tools change.
    pub fn watch_change_requests(
        &self,
    ) -> impl futures::Stream<Item = Result<HashMap<String, ToolChangeRequests>, ToolsError>>
    + Send
    + use<> {
        let tools = self.clone();
        let mut heard = self.change_requests.subscribe();
        let mut installed = self.node.personal();
        async_stream::stream! {
            loop {
                yield tools.change_requests_now().await;
                tokio::select! {
                    changed = heard.changed() => if changed.is_err() { break },
                    changed = installed.changed() => if changed.is_err() { break },
                }
            }
        }
    }

    pub(crate) async fn change_requests_now(
        &self,
    ) -> Result<HashMap<String, ToolChangeRequests>, ToolsError> {
        let me = self.me()?;
        let heard = self.change_requests.borrow().clone();
        let mut all = HashMap::new();
        for record in self.recorded() {
            let tool_id = record.network_id.to_string();
            let Ok(tool) = self.get(&tool_id).await else {
                continue;
            };
            let is_author = tool.genesis().is_some_and(|genesis| genesis.author == me);
            let mut requests = ToolChangeRequests {
                is_author,
                ..Default::default()
            };
            if let Some(Heard {
                versions,
                requests: asked,
            }) = heard.get(&tool_id)
            {
                let newest_first = asked.iter().rev();
                if is_author {
                    let waiting =
                        newest_first.filter(|request| request.state == RequestState::Waiting);
                    for request in waiting {
                        requests.waiting.push(self.info(request, versions).await);
                    }
                } else if let Some(mine) = newest_first.clone().find(|request| request.author == me)
                {
                    requests.mine = Some(self.info(mine, versions).await);
                }
            }
            all.insert(tool_id, requests);
        }
        Ok(all)
    }

    /// Opens every tool's network for a moment, a few at a time, so that
    /// change requests and their answers come in from the relay. One
    /// catch-up at a time: asking for another meanwhile does nothing.
    pub async fn catch_up(&self) {
        if self.catching_up.swap(true, Ordering::SeqCst) {
            return;
        }
        let tool_ids: Vec<String> = self
            .recorded()
            .into_iter()
            .map(|record| record.network_id.to_string())
            .collect();
        futures::stream::iter(tool_ids)
            .for_each_concurrent(CATCHING_UP_AT_ONCE, |tool_id| async move {
                let Ok(tool) = self.get(&tool_id).await else {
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
        tool_id: &str,
        change_request: OpHash,
    ) -> Result<RequestBundles, ToolsError> {
        let current = self.get(tool_id).await?;
        let (versions, request) = self.waiting_request(&current, change_request).await?;
        let requested = self.bundle_arrived(&current, request.bundle).await?;
        let checked = {
            let as_asked = requested.clone();
            off_the_runtime(move || Ok(as_asked.compile()?)).await?
        };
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
        let base = self.bundle_arrived(&current, base.bundle).await?;
        Ok(RequestBundles { base, requested })
    }

    /// Takes a waiting change request in, as the tool's author: `files`,
    /// the request as the author tried and maybe changed it, become the
    /// tool's newest version, for everyone. Gives the version's bundle hash.
    pub async fn accept_change_request(
        &self,
        tool_id: &str,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsError> {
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
        tool_id: &str,
        change_request: OpHash,
    ) -> Result<(), ToolsError> {
        let current = self.get(tool_id).await?;
        self.waiting_request(&current, change_request).await?;
        self.with_node(current, async |node| {
            node.versions().decline_change_request(change_request).await
        })
        .await??;
        Ok(())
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
                Ok::<_, tool_node::StoreError>((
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
                let waiting = async {
                    loop {
                        if let Ok(Some(files)) = node.blobs().device().read_bundle(bundle).await {
                            return files;
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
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

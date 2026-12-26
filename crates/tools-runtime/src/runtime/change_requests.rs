//! Change requests as this device knows them. A tool's network hears of
//! requests and of the author's answers while it runs: while the tool is
//! open, and during a catch-up, which opens every tool's network for a
//! moment. What this device knows of each is kept until more arrives.
//! What a request is, and answering it, is the tool's node's.

use std::{sync::atomic::Ordering, time::Duration};

use futures::StreamExt;
use serde::Serialize;
use tool::{BundleHash, NetworkId, OpHash, ToolBundle, VersionHash};
use tool_node::{ChangeRequestInfo, KnownVersions, RequestBundles, ToolNode};

use super::{ToolsRuntime, ToolsRuntimeError};

/// How long a catch-up keeps each tool's network open, for the relay to
/// hand over what it holds.
const CATCH_UP: Duration = Duration::from_secs(10);
/// How many networks a catch-up opens at once.
const CATCHING_UP_AT_ONCE: usize = 3;
/// How long opening a change request waits for its bundle to arrive.
const BUNDLE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub hash: VersionHash,
    /// The one this device runs.
    pub running: bool,
}

impl ToolsRuntime {
    /// Keeps what `node` knows now of the tool's versions and change
    /// requests, to show them once its network closes.
    pub(super) async fn refresh_known_versions(
        &self,
        node: &ToolNode,
    ) -> Result<(), tool_store::StoreError> {
        let known = node.versions().known_versions().await?;
        let tool_id = node.tool().network_id();
        self.known_versions
            .send_if_modified(|all| all.insert(tool_id, known.clone()).as_ref() != Some(&known));
        Ok(())
    }

    /// The change requests of the tool that wait for this device to answer
    /// them, as its author, newest first, as its network last said.
    pub async fn change_requests_to_answer(
        &self,
        tool_id: NetworkId,
    ) -> Result<Vec<ChangeRequestInfo>, ToolsRuntimeError> {
        Ok(match self.known_versions_of(tool_id)? {
            Some(known) => known.change_requests_to_answer(&self.blobs).await,
            None => Vec::new(),
        })
    }

    /// The newest change this device asked the tool's author for, as its
    /// network last said.
    pub async fn my_newest_change_request(
        &self,
        tool_id: NetworkId,
    ) -> Result<Option<ChangeRequestInfo>, ToolsRuntimeError> {
        Ok(match self.known_versions_of(tool_id)? {
            Some(known) => known.my_newest_change_request(&self.blobs).await,
            None => None,
        })
    }

    fn known_versions_of(
        &self,
        tool_id: NetworkId,
    ) -> Result<Option<KnownVersions>, ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        Ok(self.known_versions.borrow().get(&tool_id).cloned())
    }

    /// The tool's versions as its network last said, newest first.
    pub fn tool_versions(&self, tool_id: NetworkId) -> Result<Vec<VersionInfo>, ToolsRuntimeError> {
        let running = self.tool_record(tool_id)?.bundle_hash;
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
        futures::stream::iter(self.tool_records())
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
    /// the version it was made on.
    pub async fn change_request_bundles(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
    ) -> Result<RequestBundles, ToolsRuntimeError> {
        let tool = self.get(tool_id).await?;
        let bundles = self.with_node(tool, async |node| {
            node.change_request_bundles(change_request, BUNDLE_TIMEOUT)
                .await
        });
        Ok(bundles.await??)
    }

    /// Accepts a waiting change request, as the tool's author, with `files`,
    /// the request as the author tried and maybe changed it, and moves to the
    /// version they make. Gives its bundle hash.
    pub async fn accept_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.tool_record(tool_id)?;
        let running = self.get(tool_id).await?;
        let accepted = self
            .with_node(running, async |node| {
                let versions = node.versions();
                let accepted = versions
                    .accept_change_request(change_request, files)
                    .await?;
                self.refresh_known_versions(node).await?;
                Ok::<_, ToolsRuntimeError>(accepted)
            })
            .await??;
        let bundle_hash = accepted.bundle().hash();
        self.move_to(record, accepted, bundle_hash).await?;
        Ok(bundle_hash)
    }

    /// Turns a waiting change request down, as the tool's author.
    pub async fn decline_change_request(
        &self,
        tool_id: NetworkId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.get(tool_id).await?;
        self.with_node(tool, async |node| {
            let versions = node.versions();
            versions.decline_change_request(change_request).await?;
            self.refresh_known_versions(node).await?;
            Ok::<_, ToolsRuntimeError>(())
        })
        .await?
    }
}

//! A tool's network hears of requests and answers only while it runs: while the
//! tool is open, or during a catch-up. What it said is kept in between.

use std::{sync::atomic::Ordering, time::Duration};

use futures::StreamExt;
use tool::{BundleHash, OpHash, ToolBundle, ToolId};
use tool_node::{ChangeRequestBundles, ChangeRequestInfo, KnownVersions, ToolNode};
use tool_store::MAX_SUMMARY_CHARS;

use super::{
    ToolsRuntime, ToolsRuntimeError,
    customizations::{PreparedCustomization, withdraw_waiting},
    versions::VERSIONS_TIMEOUT,
};
use crate::personal_space::Customization;

/// For the relay to hand over what it holds.
const TIME_OPEN_PER_TOOL: Duration = Duration::from_secs(10);
const CATCHING_UP_AT_ONCE: usize = 3;
const BUNDLE_TIMEOUT: Duration = Duration::from_secs(30);

impl ToolsRuntime {
    pub(super) async fn refresh_known_versions(
        &self,
        node: &ToolNode,
    ) -> Result<(), tool_store::StoreError> {
        let known = node.versions().known_versions().await?;
        let tool_id = node.tool().id();
        self.known_versions
            .send_if_modified(|all| all.insert(tool_id, known.clone()).as_ref() != Some(&known));
        Ok(())
    }

    /// Newest first.
    pub async fn change_requests_to_answer(
        &self,
        tool_id: ToolId,
    ) -> Result<Vec<ChangeRequestInfo>, ToolsRuntimeError> {
        Ok(match self.known_versions_of(tool_id)? {
            Some(known) => known.change_requests_to_answer(&self.blobs).await,
            None => Vec::new(),
        })
    }

    /// Newest first.
    pub async fn my_change_requests(
        &self,
        tool_id: ToolId,
    ) -> Result<Vec<ChangeRequestInfo>, ToolsRuntimeError> {
        Ok(match self.known_versions_of(tool_id)? {
            Some(known) => known.my_change_requests(&self.blobs).await,
            None => Vec::new(),
        })
    }

    fn known_versions_of(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<KnownVersions>, ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        Ok(self.known_versions.borrow().get(&tool_id).cloned())
    }

    /// Does nothing while another catch-up runs.
    pub async fn fetch_change_requests_of_all_tools(&self) {
        if self.catching_up.swap(true, Ordering::SeqCst) {
            return;
        }
        futures::stream::iter(self.tool_records())
            .for_each_concurrent(CATCHING_UP_AT_ONCE, |record| async move {
                let tool_id = record.tool_id;
                let Ok(tool) = self.compiled_tool(tool_id).await else {
                    return;
                };
                let held =
                    self.with_node(tool, async |_| tokio::time::sleep(TIME_OPEN_PER_TOOL).await);
                if let Err(error) = held.await {
                    log::warn!("Could not catch up on {tool_id}: {error}");
                }
                // Now that it knows which of its proposals were accepted.
                if let Err(error) = self.bring_customization_along(tool_id).await {
                    log::warn!(
                        "The customization of {tool_id} could not be brought along: {error}"
                    );
                }
            })
            .await;
        self.catching_up.store(false, Ordering::SeqCst);
    }

    pub async fn change_request_bundles(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<ChangeRequestBundles, ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        let bundles = self.with_node(tool, async |node| {
            node.change_request_bundles(change_request, BUNDLE_TIMEOUT)
                .await
        });
        Ok(bundles.await??)
    }

    /// This device stays on the version it runs. The request is made on the
    /// author's version this device has, also when it runs a customization of it.
    /// Made from a customized tool, it has the customization's earlier proposals
    /// in it, so it replaces those still waiting.
    pub async fn create_change_request(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        summary: String,
    ) -> Result<OpHash, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        self.create_change_request_with_changing_locked(tool_id, files, summary)
            .await
    }

    /// `customized` made on `made_on` runs at once, and `proposed` goes to the
    /// author, both or neither: the customization is checked before anything is
    /// sent, and recorded once the request is.
    pub async fn customize_and_propose(
        &self,
        tool_id: ToolId,
        customized: ToolBundle,
        made_on: BundleHash,
        proposed: ToolBundle,
        summary: String,
    ) -> Result<OpHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let PreparedCustomization {
            authors_version,
            customization,
            kept: _kept,
        } = self
            .prepare_customization(tool_id, customized, made_on)
            .await?;
        let asked = self
            .create_change_request_with_changing_locked(tool_id, proposed, summary)
            .await?;
        let customization = customization.map(|customization| Customization {
            proposals: vec![asked],
            ..customization
        });
        self.settle_onto(authors_version, customization).await?;
        self.reopen_if_open(tool_id).await?;
        Ok(asked)
    }

    /// For a customization merged into other rules: those can only be proposed,
    /// so the author's version runs while the author decides.
    pub async fn propose_and_remove_customization(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        summary: String,
    ) -> Result<OpHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let asked = self
            .create_change_request_with_changing_locked(tool_id, files, summary)
            .await?;
        self.remove_customization_with_changing_locked(tool_id)
            .await?;
        Ok(asked)
    }

    async fn create_change_request_with_changing_locked(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        summary: String,
    ) -> Result<OpHash, ToolsRuntimeError> {
        let authors_version = self.tool_record(tool_id)?.bundle_hash;
        // One made on another of the person's devices never ran here, so what
        // is proposed now doesn't have it.
        let replaced = match self.customization(tool_id) {
            Some(customization) if self.blobs.has(customization.bundle).await => {
                customization.proposals
            }
            _ => Vec::new(),
        };
        // What the model wrote may be longer than a request can say.
        let summary: String = summary.chars().take(MAX_SUMMARY_CHARS).collect();
        let running = self.compiled_tool(tool_id).await?;
        self.change_versions(running, async |node| {
            // On a tool only just installed it may still be on its way. If it
            // doesn't come, the request is refused for that.
            node.wait_until_author_published_bundle(authors_version, VERSIONS_TIMEOUT)
                .await;
            let asking = node
                .versions()
                .create_change_request_on(authors_version, files, summary);
            let asked = asking.await?;
            withdraw_waiting(node, &replaced).await?;
            Ok(asked)
        })
        .await
    }

    /// `files` are the request as the author tried and maybe changed it.
    pub async fn accept_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let running = self.compiled_tool(tool_id).await?;
        let accepted = self
            .change_versions(running, async |node| {
                let versions = node.versions();
                versions.accept_change_request(change_request, files).await
            })
            .await?;
        let bundle_hash = accepted.bundle().hash();
        self.set_installed_version(accepted).await?;
        Ok(bundle_hash)
    }

    pub async fn withdraw_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        self.change_versions(tool, async |node| {
            node.versions()
                .withdraw_change_request(change_request)
                .await
        })
        .await?;
        Ok(())
    }

    pub async fn decline_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        self.change_versions(tool, async |node| {
            node.versions().decline_change_request(change_request).await
        })
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

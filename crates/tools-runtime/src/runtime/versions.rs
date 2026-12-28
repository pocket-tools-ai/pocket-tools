use std::{sync::Arc, time::Duration};

use tool::{BundleHash, GenesisNonce, Tool, ToolBundle, ToolError, ToolId};
use tool_node::{ToolNode, ToolNodeError};

use super::{ToolsRuntime, ToolsRuntimeError, run_blocking};

pub(super) const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// Only `check_new_tool` and `check_published` make one, so nothing is installed
/// unchecked.
#[derive(Debug)]
pub struct CheckedTool {
    tool: Tool,
    origin: Origin,
}

#[derive(Debug)]
enum Origin {
    NewByThisDevice,
    PublishedByItsAuthor,
}

impl CheckedTool {
    pub fn tool(&self) -> &Tool {
        &self.tool
    }
}

#[derive(Debug)]
pub enum PublishedCheck {
    Published(CheckedTool),
    AlreadyInstalled(ToolId),
}

async fn compile_and_check_scenarios(bundle: ToolBundle) -> Result<Tool, ToolsRuntimeError> {
    run_blocking(move || {
        let tool = bundle.compile()?;
        let broken = tool.check_scenarios();
        if !broken.is_empty() {
            return Err(ToolError(broken).into());
        }
        Ok(tool)
    })
    .await
}

impl ToolsRuntime {
    pub fn add_genesis_by_this_device(
        &self,
        files: ToolBundle,
    ) -> Result<ToolBundle, ToolsRuntimeError> {
        let nonce = GenesisNonce::from(uuid::Uuid::new_v4().into_bytes());
        Ok(files.with_genesis_of(self.me()?, nonce))
    }

    pub async fn check_new_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<CheckedTool, ToolsRuntimeError> {
        Ok(CheckedTool {
            tool: compile_and_check_scenarios(first_version).await?,
            origin: Origin::NewByThisDevice,
        })
    }

    pub async fn check_published(
        &self,
        bundle: ToolBundle,
    ) -> Result<PublishedCheck, ToolsRuntimeError> {
        // Only here: the versions that follow are its author's to check.
        let tool = compile_and_check_scenarios(bundle).await?;
        let tool_id = tool.id();
        if self.find_tool_record(tool_id).is_some() {
            return Ok(PublishedCheck::AlreadyInstalled(tool_id));
        }
        let tool = Arc::new(tool);
        let passing = tool_node::ToolNodeConfig {
            tool: tool.clone(),
            credentials: self.data_folder.credentials()?,
            blobs: self.blobs.clone(),
            relays: self.relays.clone(),
            iroh_relay: self.iroh_relay.clone(),
            dir: self.data_folder.new_temporary_network_dir()?,
        };
        let published =
            tool_node::check_author_published_in_temporary_node(passing, VERSIONS_TIMEOUT).await?;
        if !published {
            return Err(ToolsRuntimeError::Refused(
                "this tool could not be checked: its author's versions have not arrived, or this is not one of them"
                    .to_string(),
            ));
        }
        Ok(PublishedCheck::Published(CheckedTool {
            tool: Arc::unwrap_or_clone(tool),
            origin: Origin::PublishedByItsAuthor,
        }))
    }

    pub async fn create_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<ToolId, ToolsRuntimeError> {
        self.install(self.check_new_tool(first_version).await?)
            .await
    }

    pub async fn install(&self, checked: CheckedTool) -> Result<ToolId, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        self.install_with_changing_locked(checked).await
    }

    pub(super) async fn install_with_changing_locked(
        &self,
        CheckedTool { tool, origin }: CheckedTool,
    ) -> Result<ToolId, ToolsRuntimeError> {
        let tool_id = tool.id();
        let tool = Arc::new(tool);
        // Keeps the bundle until the tool runs it.
        let _stored;
        match origin {
            Origin::NewByThisDevice => {
                self.change_versions(tool.clone(), async |node| {
                    node.versions().publish_first_version().await
                })
                .await?;
            }
            // The person agreed twice.
            Origin::PublishedByItsAuthor if self.find_tool_record(tool_id).is_some() => {
                return Ok(tool_id);
            }
            Origin::PublishedByItsAuthor => {
                _stored = self.blobs.put_bundle(tool.bundle()).await?;
            }
        }
        self.set_installed_version(tool).await?;
        Ok(tool_id)
    }

    pub async fn publish_new_version(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
    ) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let running = self.compiled_tool(tool_id).await?;
        let newest = self
            .change_versions(running, async |node| {
                node.versions().publish_new_version(files).await
            })
            .await?;
        self.set_installed_version(newest).await
    }

    pub(super) async fn change_versions<T>(
        &self,
        tool: Arc<Tool>,
        change: impl AsyncFnOnce(&ToolNode) -> Result<T, ToolNodeError>,
    ) -> Result<T, ToolsRuntimeError> {
        self.with_node(tool, async |node| {
            let changed = change(node).await?;
            self.refresh_known_versions(node).await?;
            Ok(changed)
        })
        .await?
    }

    /// Never the person's customization: nobody could install what no author
    /// published.
    pub async fn upload_authors_version(
        &self,
        tool_id: ToolId,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let bundle = self.tool_record(tool_id)?.bundle_hash;
        let tool = self.compiled_tool(tool_id).await?;
        self.upload_bundle_through(tool, bundle).await?;
        Ok(bundle)
    }

    /// As this device runs it, with the person's customization. It says nothing of
    /// the tool it was made from: whoever had that could join it and read its data.
    pub async fn upload_without_owner(
        &self,
        tool_id: ToolId,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        let without_owner = tool.bundle().clone().without_owner();
        let (bundle, _kept) = self.blobs.put_bundle(&without_owner).await?;
        self.upload_bundle_through(tool, bundle).await?;
        Ok(bundle)
    }

    async fn upload_bundle_through(
        &self,
        tool: Arc<Tool>,
        bundle: BundleHash,
    ) -> Result<(), ToolsRuntimeError> {
        if self.relays.is_none() {
            return Err(ToolsRuntimeError::Refused(
                "there is no relay to share tools through".to_string(),
            ));
        }
        self.with_node(tool, async |node| node.blobs().upload_bundle(bundle).await)
            .await??;
        Ok(())
    }

    /// With the person's customization brought onto it. Its bundle must be on
    /// this device already, and the caller hold `changing`.
    pub(super) async fn set_installed_version(
        &self,
        authors_version: Arc<Tool>,
    ) -> Result<(), ToolsRuntimeError> {
        let customization = self.customization(authors_version.id());
        self.bring_onto_and_record(authors_version, customization)
            .await
    }
}

#[cfg(test)]
mod tests;

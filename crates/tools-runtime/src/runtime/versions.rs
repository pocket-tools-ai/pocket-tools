//! This device's part in a tool's versions. Making a tool makes this device
//! its author and publishes its first version; installing someone's tool
//! checks that its author published exactly that bundle; the author
//! publishes newer versions, and a tool moves to the newest one when it is
//! told to, which the app does as it opens it.
//!
//! What a version is, and what makes one sound, is the tool's node's to
//! say. Here are the tool's bundle on this device and its record in the
//! personal space.

use std::{sync::Arc, time::Duration};

use tool::{BundleHash, GenesisNonce, Tool, ToolBundle, ToolError, ToolId};
use tool_node::{ToolNode, ToolNodeError};

use super::{ToolsRuntime, ToolsRuntimeError, locked, run_blocking};
use crate::personal_space::{PersonalOp, ToolRecord};

/// How long installing, or asking the author for a change, waits for the
/// author's versions to arrive.
pub(super) const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// Only `check_new_tool` and `check_published` give one, so nothing gets
/// installed unchecked.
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

/// What a bundle that names an author is to this device.
#[derive(Debug)]
pub enum PublishedCheck {
    Published(CheckedTool),
    AlreadyInstalled(ToolId),
}

/// The tool these files make, if its rules keep the scenarios it comes with.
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
    /// These files as a tool this device makes now. Nothing of it exists
    /// anywhere until its first version is published.
    pub fn add_genesis_by_this_device(
        &self,
        files: ToolBundle,
    ) -> Result<ToolBundle, ToolsRuntimeError> {
        let nonce = GenesisNonce::from(uuid::Uuid::new_v4().into_bytes());
        Ok(files.with_genesis_of(self.me()?, nonce))
    }

    /// Checks the files of a tool this device would create, before it does:
    /// its rules must keep the scenarios it comes with. Nothing of it stays
    /// on the device.
    pub async fn check_new_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<CheckedTool, ToolsRuntimeError> {
        Ok(CheckedTool {
            tool: compile_and_check_scenarios(first_version).await?,
            origin: Origin::NewByThisDevice,
        })
    }

    /// Checks someone's tool before it is installed: its rules must keep the
    /// scenarios it comes with, and it must be a version that the author its
    /// genesis names published, which the tool's network says.
    pub async fn check_published(
        &self,
        bundle: ToolBundle,
    ) -> Result<PublishedCheck, ToolsRuntimeError> {
        // Once, here: the versions that follow are its author's to check.
        let tool = compile_and_check_scenarios(bundle).await?;
        let tool_id = tool.id();
        if self.find_tool_record(tool_id).is_some() {
            return Ok(PublishedCheck::AlreadyInstalled(tool_id));
        }
        let tool = Arc::new(tool);
        // Somewhere of its own, gone once the answer is known: nothing of a
        // tool that was only looked at stays on the device.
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
        // Until the tool runs it, what stores the bundle keeps it.
        let _stored;
        match origin {
            Origin::NewByThisDevice => {
                self.change_versions(tool.clone(), async |node| {
                    node.versions().publish_first_version().await
                })
                .await?;
            }
            // Agreed to twice.
            Origin::PublishedByItsAuthor if self.find_tool_record(tool_id).is_some() => {
                return Ok(tool_id);
            }
            Origin::PublishedByItsAuthor => {
                _stored = self.blobs.put_bundle(tool.bundle()).await?;
            }
        }
        self.run_version(tool).await?;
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
        self.run_version(newest).await
    }

    /// Whoever shows the versions is told before this resolves.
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

    /// Makes sure the relay holds the bundle the tool runs; gives the hash a
    /// link names it by.
    pub async fn upload_running_bundle(
        &self,
        tool_id: ToolId,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        if self.relays.is_none() {
            return Err(ToolsRuntimeError::Refused(
                "there is no relay to share tools through".to_string(),
            ));
        }
        let tool = self.compiled_tool(tool_id).await?;
        let bundle = record.bundle_hash;
        self.with_node(tool, async |node| node.blobs().upload_bundle(bundle).await)
            .await??;
        Ok(bundle)
    }

    /// This device must have its bundle already, and the caller hold
    /// `changing`.
    pub(super) async fn run_version(&self, tool: Arc<Tool>) -> Result<(), ToolsRuntimeError> {
        let tool_id = tool.id();
        let bundle_hash = tool.bundle().hash();
        self.blobs.keep_running_bundle(tool_id, bundle_hash).await?;
        locked(&self.compiled).insert(tool_id, tool);
        // The record must never name a bundle the device could lose.
        self.blobs.flush_to_disk().await?;
        self.personal_space
            .publish(PersonalOp::ToolInstalled(ToolRecord {
                tool_id,
                bundle_hash,
            }))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

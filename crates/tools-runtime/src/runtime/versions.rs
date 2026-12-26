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

use tool::{BundleHash, GenesisNonce, NetworkId, Tool, ToolBundle, ToolError};

use super::{ToolsRuntime, ToolsRuntimeError, locked, run_blocking};
use crate::personal_space::ToolRecord;

/// How long installing, or asking the author for a change, waits for the
/// author's versions to arrive.
pub(super) const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// Someone's tool, in a version that its author published, for the person to
/// install or not. Only `check_published` gives one.
#[derive(Debug)]
pub struct PublishedTool(Tool);

impl PublishedTool {
    pub fn tool(&self) -> &Tool {
        &self.0
    }
}

/// What a bundle that names an author is to this device.
#[derive(Debug)]
pub enum PublishedCheck {
    Published(PublishedTool),
    AlreadyInstalled(NetworkId),
}

/// The tool these files make, if its rules keep the scenarios it comes with.
async fn keeping_its_scenarios(bundle: ToolBundle) -> Result<Tool, ToolsRuntimeError> {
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
        Ok(files.made_by(self.me()?, nonce))
    }

    /// Checks the files of a tool this device would create, before it does:
    /// its rules must keep the scenarios it comes with. Nothing of it stays
    /// on the device.
    pub async fn check_new_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<Tool, ToolsRuntimeError> {
        keeping_its_scenarios(first_version).await
    }

    /// Checks someone's tool before it is installed: its rules must keep the
    /// scenarios it comes with, and it must be a version that the author its
    /// genesis names published, which the tool's network says.
    pub async fn check_published(
        &self,
        bundle: ToolBundle,
    ) -> Result<PublishedCheck, ToolsRuntimeError> {
        // Once, here: the versions that follow are its author's to check.
        let tool = keeping_its_scenarios(bundle).await?;
        let network = tool.network_id();
        if self.find_tool_record(network).is_some() {
            return Ok(PublishedCheck::AlreadyInstalled(network));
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
        let tool = PublishedTool(Arc::unwrap_or_clone(tool));
        Ok(PublishedCheck::Published(tool))
    }

    /// Installs someone's tool; gives its id.
    pub async fn install_published(
        &self,
        PublishedTool(tool): PublishedTool,
    ) -> Result<NetworkId, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let network = tool.network_id();
        if self.find_tool_record(network).is_some() {
            return Ok(network);
        }
        let bundle_hash = self.blobs.put_bundle(tool.bundle()).await?.0;
        self.record_as_installed(Arc::new(tool), bundle_hash).await
    }

    /// Creates a tool of this device's from the files of its first version,
    /// as `add_genesis_by_this_device` gives them, which must keep the scenarios they come
    /// with: publishes them and installs it. Gives its id.
    pub async fn create_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<NetworkId, ToolsRuntimeError> {
        let made = keeping_its_scenarios(first_version).await?;
        let _changing = self.changing.lock().await;
        self.publish_first_version_and_install(Arc::new(made)).await
    }

    /// Publishes the first version of a tool this device made, and installs
    /// it; gives its id. Whoever calls holds the tool's changes.
    pub(super) async fn publish_first_version_and_install(
        &self,
        made: Arc<Tool>,
    ) -> Result<NetworkId, ToolsRuntimeError> {
        let bundle_hash = self
            .with_node(made.clone(), async |node| {
                let bundle_hash = node.versions().publish_first_version().await?;
                // Read again at once, so that what it changed is told before
                // this resolves.
                self.refresh_known_versions(node).await?;
                Ok::<_, ToolsRuntimeError>(bundle_hash)
            })
            .await??;
        self.record_as_installed(made, bundle_hash).await
    }

    /// Keeps the bundle the tool runs and writes its record; gives its id.
    async fn record_as_installed(
        &self,
        tool: Arc<Tool>,
        bundle_hash: BundleHash,
    ) -> Result<NetworkId, ToolsRuntimeError> {
        let network_id = tool.network_id();
        self.blobs
            .keep_running_bundle(network_id, bundle_hash)
            .await?;
        locked(&self.compiled).insert(network_id, tool);
        self.save_record(ToolRecord {
            network_id,
            bundle_hash,
        })
        .await?;
        Ok(network_id)
    }

    /// Makes sure the relay holds the bundle the tool runs; gives the hash a
    /// link names it by.
    pub async fn share(&self, tool_id: NetworkId) -> Result<BundleHash, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        if self.relays.is_none() {
            return Err(ToolsRuntimeError::Refused(
                "there is no relay to share tools through".to_string(),
            ));
        }
        let tool = self.get(tool_id).await?;
        let bundle = record.bundle_hash;
        self.with_node(tool, async |node| node.blobs().upload_bundle(bundle).await)
            .await??;
        Ok(bundle)
    }

    /// Makes the tool run another bundle, which this device has, and keeps
    /// it instead of the one it ran. Whoever calls holds the tool's changes.
    pub(super) async fn move_to(
        &self,
        record: ToolRecord,
        tool: Arc<Tool>,
        bundle_hash: BundleHash,
    ) -> Result<(), ToolsRuntimeError> {
        self.blobs
            .keep_running_bundle(record.network_id, bundle_hash)
            .await?;
        locked(&self.compiled).insert(record.network_id, tool);
        self.save_record(ToolRecord {
            bundle_hash,
            ..record
        })
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

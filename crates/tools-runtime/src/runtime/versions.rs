use std::{sync::Arc, time::Duration};

use tool::{BundleHash, GenesisNonce, InviteCode, Tool, ToolBundle, ToolError, ToolId};
use tool_node::{PublishedBy, ToolNode, ToolNodeError};

use super::{ToolsRuntime, ToolsRuntimeError, locked, run_blocking};
use crate::personal_space::{PersonalOp, ToolRecord};

pub(super) const VERSIONS_TIMEOUT: Duration = Duration::from_secs(30);

/// Only `check_new_tool` and `check_published` make one, so nothing is installed
/// unchecked.
#[derive(Debug)]
pub struct CheckedTool {
    tool: Tool,
    origin: Origin,
    invite_code: Option<InviteCode>,
    cloned_from: Option<ToolId>,
    published_by: Vec<PublishedBy>,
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

    /// Its authors, as far as they have said who they are. Empty for a new tool.
    pub fn published_by(&self) -> &[PublishedBy] {
        &self.published_by
    }

    pub(super) fn invited_with(self, code: InviteCode) -> Self {
        CheckedTool {
            invite_code: Some(code),
            ..self
        }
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
            invite_code: None,
            cloned_from: None,
            published_by: Vec::new(),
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
        let published_by =
            tool_node::look_at_published_in_temporary_node(passing, VERSIONS_TIMEOUT).await?;
        let Some(published_by) = published_by else {
            return Err(ToolsRuntimeError::Refused(
                "this tool could not be checked: its author's versions have not arrived, or this is not one of them"
                    .to_string(),
            ));
        };
        Ok(PublishedCheck::Published(CheckedTool {
            tool: Arc::unwrap_or_clone(tool),
            origin: Origin::PublishedByItsAuthor,
            invite_code: None,
            cloned_from: None,
            published_by,
        }))
    }

    pub async fn create_tool(
        &self,
        first_version: ToolBundle,
    ) -> Result<ToolId, ToolsRuntimeError> {
        self.install(self.check_new_tool(first_version).await?)
            .await
    }

    pub async fn create_clone(
        &self,
        first_version: ToolBundle,
        original: ToolId,
    ) -> Result<ToolId, ToolsRuntimeError> {
        let mut checked = self.check_new_tool(first_version).await?;
        checked.cloned_from = Some(original);
        self.install(checked).await
    }

    pub async fn install(&self, checked: CheckedTool) -> Result<ToolId, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        self.install_with_changing_locked(checked).await
    }

    pub(super) async fn install_with_changing_locked(
        &self,
        CheckedTool {
            tool,
            origin,
            invite_code,
            cloned_from,
            published_by: _,
        }: CheckedTool,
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
        self.record_version(tool, cloned_from).await?;
        if let Some(code) = invite_code {
            self.remember_invite_code(tool_id, code).await?;
        }
        Ok(tool_id)
    }

    pub async fn publish_new_version(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
    ) -> Result<(), ToolsRuntimeError> {
        self.publish_and_run(tool_id, async |node| {
            node.versions().publish_new_version(files).await
        })
        .await?;
        Ok(())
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

    pub async fn upload_installed_version(
        &self,
        tool_id: ToolId,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let bundle = self.tool_record(tool_id)?.bundle_hash;
        let tool = self.compiled_tool(tool_id).await?;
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

    /// Its bundle must be on this device already, and the caller hold `changing`.
    pub(super) async fn set_installed_version(
        &self,
        version: Arc<Tool>,
    ) -> Result<(), ToolsRuntimeError> {
        self.record_version(version, None).await
    }

    async fn record_version(
        &self,
        version: Arc<Tool>,
        cloned_from: Option<ToolId>,
    ) -> Result<(), ToolsRuntimeError> {
        let tool_id = version.id();
        let record = ToolRecord {
            network_id: version.network_id(),
            bundle_hash: version.bundle().hash(),
            cloned_from,
        };
        let before = self.find_tool_record(tool_id);
        // The personal space must never name a bundle the device could lose: the
        // new one is kept before it does, and the old let go after.
        let bundles = [Some(&record), before.as_ref()];
        let kept_while_publishing: Vec<BundleHash> = bundles
            .into_iter()
            .flatten()
            .map(|record| record.bundle_hash)
            .collect();
        self.blobs
            .keep_running_bundles(record.network_id, &kept_while_publishing)
            .await?;
        self.blobs.flush_to_disk().await?;
        if before.is_none_or(|before| before.bundle_hash != record.bundle_hash) {
            let installed = PersonalOp::ToolInstalled(record.clone());
            self.personal_space.publish(installed).await?;
        }
        locked(&self.compiled).insert(tool_id, version);
        self.tell_followers_who_answers_changed();
        self.blobs
            .keep_running_bundles(record.network_id, &[record.bundle_hash])
            .await?;
        Ok(())
    }

    /// Another of the person's devices may move a tool to another version: this one
    /// follows.
    pub(super) fn follow_personal_space(&self) -> tokio::task::JoinHandle<()> {
        let tools = self.clone();
        let mut personal = self.personal_space.contents();
        tokio::spawn(async move {
            let mut before = personal.borrow_and_update().tools.clone();
            while personal.changed().await.is_ok() {
                let now = personal.borrow_and_update().tools.clone();
                let moved = now.iter().filter(|record| !before.contains(record));
                let moved: Vec<ToolId> = moved.map(|record| record.tool_id()).collect();
                before = now;
                for tool_id in moved {
                    tools.run_recorded_version(tool_id).await;
                }
            }
        })
    }

    async fn run_recorded_version(&self, tool_id: ToolId) {
        let _changing = self.changing.lock().await;
        // Removed meanwhile.
        let Some(record) = self.find_tool_record(tool_id) else {
            return;
        };
        let compiled = locked(&self.compiled)
            .get(&tool_id)
            .map(|tool| tool.bundle().hash());
        if compiled.is_some_and(|compiled| compiled != record.bundle_hash) {
            locked(&self.compiled).remove(&tool_id);
            if let Err(error) = self.reopen_if_open(tool_id).await {
                log::warn!("{tool_id} could not open again on what it runs now: {error}");
            }
        }
    }

    pub(super) async fn compiled_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<Arc<Tool>, ToolsRuntimeError> {
        let files = self.read_bundle(bundle).await?;
        Ok(Arc::new(run_blocking(move || Ok(files.compile()?)).await?))
    }

    pub(super) async fn read_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<ToolBundle, ToolsRuntimeError> {
        self.blobs
            .read_bundle(bundle)
            .await?
            .ok_or(ToolsRuntimeError::NoBundle)
    }
}

#[cfg(test)]
mod tests;

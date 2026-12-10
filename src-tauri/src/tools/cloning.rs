//! Cloning a tool: a new tool of this device's, made from the version it
//! runs, under a name of its own. Its origin points back at the original,
//! and that is all that ties them: the clone has its own network, its own
//! versions, and nothing goes back upstream. Its data starts empty; what
//! the original had, as this device has it, is offered to it, and the clone
//! decides what to write again.

use std::sync::Arc;

use tool::{Tool, ToolBundle};
use tool_node::{CarriedOver, carried_over};

use super::{Tools, ToolsError, locked, off_the_runtime, versions::hex, write};
use crate::app_node::ToolRecord;

/// What a clone's name may be.
const MAX_NAME_CHARS: usize = 80;

impl Tools {
    /// Clones the tool as a new one called `name`; gives the clone's id.
    pub async fn clone_tool(&self, tool_id: &str, name: &str) -> Result<String, ToolsError> {
        let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
        if name.is_empty() {
            return Err(ToolsError::Refused("a clone needs a name".to_string()));
        }
        let _changing = self.changing.lock().await;
        let original = self.get(tool_id).await?;
        let nonce = uuid::Uuid::new_v4().simple().to_string();
        let clone = renamed(&original, &name)?.cloned_by(&original, &self.me()?, &nonce);
        let clone = Arc::new(off_the_runtime(move || Ok(clone.compile()?)).await?);

        // What the original has on this device, for the clone to take what
        // it wants of it.
        let offered = self
            .with_node(original, async |node| node.store().public_data())
            .await??;

        // A clone is this device's own: never shared until it shares it.
        let bundle_hash = self.publish(&clone, &clone, false, None).await?;
        let network_id = hex(clone.network_id());
        if !offered.is_empty() {
            carried_over::keep(&self.files.network_dir(&network_id)?, &offered)?;
        }
        let clone_id = write(&self.files, &clone)?;
        locked(&self.compiled).insert(clone_id.clone(), clone);
        self.save_record(ToolRecord {
            tool_id: clone_id.clone(),
            bundle_hash,
            network_id,
            shared: false,
            edited_from: None,
        })
        .await?;
        Ok(clone_id)
    }

    /// What the tool is offered of the one it was cloned from: nothing,
    /// unless it is a clone.
    pub fn carried_over(&self, tool_id: &str) -> Result<Vec<CarriedOver>, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        Ok(carried_over::read(
            &self.files.network_dir(&record.network_id)?,
        )?)
    }
}

/// The tool's files with another name in the manifest.
fn renamed(tool: &Tool, name: &str) -> Result<ToolBundle, ToolsError> {
    let mut files = tool.files().clone();
    let mut manifest = tool.manifest.clone();
    manifest.name = name.to_string();
    let manifest = serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?;
    files.insert(tool::MANIFEST_PATH.to_string(), manifest);
    Ok(ToolBundle::new(files)?)
}

#[cfg(test)]
mod tests;

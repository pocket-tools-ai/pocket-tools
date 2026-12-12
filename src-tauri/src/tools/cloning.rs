//! Cloning a tool: a new tool of this device's, made from the version it
//! runs, under a name of its own. Its origin points back at the original,
//! and that is all that ties them: the clone has its own network, its own
//! versions, and nothing goes back upstream. Its data starts empty: nothing
//! of the original's is carried over.

use std::sync::Arc;

use tool::{Tool, ToolBundle};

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

        // A clone is this device's own: never shared until it shares it.
        let bundle_hash = self.publish(&clone, &clone, false, None).await?;
        let network_id = hex(clone.network_id());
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

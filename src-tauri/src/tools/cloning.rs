//! Cloning a tool: a new tool of this device's, made from the version it
//! runs, under a name of its own. Nothing ties it to the original: the clone
//! has its own genesis, network and versions, and nothing goes back
//! upstream. Its data starts empty: nothing of the original's is carried
//! over.

use std::sync::Arc;

use tool::{GenesisNonce, NetworkId, Tool, ToolBundle};

use super::{Tools, ToolsError, off_the_runtime};

/// What a clone's name may be.
const MAX_NAME_CHARS: usize = 80;

impl Tools {
    /// Clones the tool as a new one called `name`; gives the clone's id.
    pub async fn clone_tool(
        &self,
        tool_id: NetworkId,
        name: &str,
    ) -> Result<NetworkId, ToolsError> {
        let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
        if name.is_empty() {
            return Err(ToolsError::Refused("a clone needs a name".to_string()));
        }
        let _changing = self.changing.lock().await;
        let original = self.get(tool_id).await?;
        let nonce = GenesisNonce::from(uuid::Uuid::new_v4().into_bytes());
        let clone = renamed(&original, &name)?.made_by(self.me()?, nonce);
        let clone = Arc::new(off_the_runtime(move || Ok(clone.compile()?)).await?);
        self.add(clone, false).await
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

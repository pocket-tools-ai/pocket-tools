//! Cloning a tool: a new tool of this device's, made from the version it
//! runs, under a name of its own. Nothing ties it to the original: the clone
//! has its own genesis, network and versions, and nothing goes back
//! upstream. Its data starts empty: nothing of the original's is carried
//! over.

use std::sync::Arc;

use tool::{NetworkId, ToolError, tool_name};

use super::{Tools, ToolsError, off_the_runtime};

impl Tools {
    /// Clones the tool as a new one called `name`; gives the clone's id.
    pub async fn clone_tool(
        &self,
        tool_id: NetworkId,
        name: &str,
    ) -> Result<NetworkId, ToolsError> {
        let name = tool_name(name)
            .ok_or_else(|| ToolsError::Refused("a clone needs a name".to_string()))?;
        let _changing = self.changing.lock().await;
        let original = self.get(tool_id).await?;
        let renamed = tool_editor::renamed(original.bundle(), original.name(), &name)
            .map_err(|problem| ToolError(vec![problem]))?;
        let clone = self.made_here(renamed)?;
        let clone = Arc::new(off_the_runtime(move || Ok(clone.compile()?)).await?);
        self.begin(clone).await
    }
}

#[cfg(test)]
mod tests;

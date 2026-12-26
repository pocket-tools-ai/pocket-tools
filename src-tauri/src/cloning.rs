//! Cloning a tool: a new tool of this device's, made from the version it
//! runs, under a name of its own. Nothing ties it to the original: the clone
//! has its own genesis, network and versions, and nothing goes back
//! upstream. Its data starts empty: nothing of the original's is carried
//! over.

use tool::{ToolError, ToolId, tool_name};
use tools_runtime::{ToolsRuntime, ToolsRuntimeError};

/// Clones the tool as a new one called `name`; gives the clone's id.
pub async fn clone_tool(
    tools: &ToolsRuntime,
    tool_id: ToolId,
    name: &str,
) -> Result<ToolId, ToolsRuntimeError> {
    let name = tool_name(name)
        .ok_or_else(|| ToolsRuntimeError::Refused("a clone needs a name".to_string()))?;
    let original = tools.compiled_tool(tool_id).await?;
    let renamed = tool_editor::renamed(original.bundle(), original.name(), &name)
        .map_err(|problem| ToolError(vec![problem]))?;
    tools
        .create_tool(tools.add_genesis_by_this_device(renamed)?)
        .await
}

#[cfg(test)]
mod tests;

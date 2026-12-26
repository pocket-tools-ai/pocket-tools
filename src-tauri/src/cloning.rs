//! Nothing ties a clone to the original, and none of the original's data is carried over.

use tool::{ToolError, ToolId, tool_name};
use tools_runtime::{ToolsRuntime, ToolsRuntimeError};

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

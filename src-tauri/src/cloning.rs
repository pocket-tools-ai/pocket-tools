//! None of the original's data is carried over: the clone may ask the original for it, which only
//! this device can tell it.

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
    let clone = tools
        .create_tool(tools.add_genesis_by_this_device(renamed)?)
        .await?;
    tools.remember_original(clone, tool_id).await?;
    Ok(clone)
}

#[cfg(test)]
mod tests;

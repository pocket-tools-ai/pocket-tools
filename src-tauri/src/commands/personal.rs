use tauri::State;

use super::CommandError;
use tools_runtime::{InstalledTool, ToolsRuntime};

/// The installed tools as the launcher lists them.
#[tauri::command]
#[specta::specta]
pub async fn installed_tools(
    tools: State<'_, ToolsRuntime>,
) -> Result<Vec<InstalledTool>, CommandError> {
    Ok(tools.installed_tools().await)
}

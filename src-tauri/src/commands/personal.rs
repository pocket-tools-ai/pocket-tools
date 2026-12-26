use tauri::State;

use super::CommandError;
use tools_runtime::{Identity, InstalledTool, ToolsRuntime};

/// The installed tools, the identity tool among them.
#[tauri::command]
#[specta::specta]
pub async fn installed_tools(
    tools: State<'_, ToolsRuntime>,
) -> Result<Vec<InstalledTool>, CommandError> {
    Ok(tools.installed_tools().await)
}

/// Who the person is, or nothing where there never was an identity tool.
#[tauri::command]
#[specta::specta]
pub async fn identity(tools: State<'_, ToolsRuntime>) -> Result<Option<Identity>, CommandError> {
    Ok(tools.identity().await?)
}

#[tauri::command]
#[specta::specta]
pub async fn save_identity(
    tools: State<'_, ToolsRuntime>,
    identity: Identity,
) -> Result<(), CommandError> {
    Ok(tools.save_identity(identity).await?)
}

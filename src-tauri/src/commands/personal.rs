use tauri::State;

use super::{CommandError, changing_tools};
use crate::changed::Mutated;
use tool::NetworkId;
use tools_runtime::{Identity, IdentityPermission, InstalledTool, Permission, ToolsRuntime};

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

/// The tools that asked who the person is, and what they said to each.
#[tauri::command]
#[specta::specta]
pub async fn identity_permissions(
    tools: State<'_, ToolsRuntime>,
) -> Result<Vec<IdentityPermission>, CommandError> {
    Ok(tools.identity_permissions().await?)
}

#[tauri::command]
#[specta::specta]
pub async fn set_identity_permission(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
    permission: Permission,
) -> Result<Mutated<()>, CommandError> {
    let said = IdentityPermission {
        tool_id,
        permission,
    };
    changing_tools(&tools, tools.set_identity_permission(said)).await
}

use tauri::State;

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;
use tool::NetworkId;
use tools_runtime::{AvatarChange, IdentityPermission, InstalledTool, Permission, ToolsRuntime};

/// The installed tools, the identity tool among them.
#[tauri::command]
#[specta::specta]
pub async fn installed_tools(
    tools: State<'_, ToolsRuntime>,
) -> Result<Vec<InstalledTool>, CommandError> {
    Ok(tools.installed_tools().await)
}

/// The name the person goes by, empty until they say it, or nothing where
/// there never was an identity tool.
#[tauri::command]
#[specta::specta]
pub async fn identity_name(tools: State<'_, ToolsRuntime>) -> Result<Option<String>, CommandError> {
    Ok(tools.identity_name().await?)
}

/// The person's picture, in base64.
#[tauri::command]
#[specta::specta]
pub async fn identity_avatar_jpeg(
    tools: State<'_, ToolsRuntime>,
) -> Result<Option<String>, CommandError> {
    let avatar = tools.identity_avatar_jpeg().await?;
    Ok(avatar.map(|avatar| avatar.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn save_identity(
    tools: State<'_, ToolsRuntime>,
    name: String,
    avatar: AvatarChange,
) -> Result<(), CommandError> {
    Ok(tools.save_identity(&name, avatar).await?)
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
) -> Result<WithWhatChanged<()>, CommandError> {
    let said = IdentityPermission {
        tool_id,
        permission,
    };
    run_and_report_changed_tools(&tools, tools.set_identity_permission(said)).await
}

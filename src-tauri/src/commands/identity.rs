use tauri::State;

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;
use tool::ToolId;
use tools_runtime::{
    AvatarChange, BrokenTool, IdentityPermission, InstalledTool, Permission, ToolsRuntime,
};

#[tauri::command]
#[specta::specta]
pub async fn installed_tools(
    tools: State<'_, ToolsRuntime>,
) -> Result<Vec<InstalledTool>, CommandError> {
    Ok(tools.installed_tools().await)
}

/// Apart from the list, which shows at once: this compiles every tool.
#[tauri::command]
#[specta::specta]
pub async fn broken_tools(tools: State<'_, ToolsRuntime>) -> Result<Vec<BrokenTool>, CommandError> {
    Ok(tools.broken_tools().await)
}

/// For opening one, which must not wait for the others. `None` if it works.
#[tauri::command]
#[specta::specta]
pub async fn broken_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<Option<BrokenTool>, CommandError> {
    Ok(tools.broken_tool(tool_id).await)
}

/// Empty until the person says it; `None` where there never was an identity tool.
#[tauri::command]
#[specta::specta]
pub async fn identity_name(tools: State<'_, ToolsRuntime>) -> Result<Option<String>, CommandError> {
    Ok(tools.identity_name().await?)
}

/// In base64.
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
    tool_id: ToolId,
    permission: Permission,
) -> Result<WithWhatChanged<()>, CommandError> {
    let said = IdentityPermission {
        tool_id,
        permission,
    };
    run_and_report_changed_tools(&tools, Box::pin(tools.set_identity_permission(said))).await
}

use tauri::State;

use super::CommandError;
use crate::tools::{InstalledTool, Tools};

/// The installed tools as the launcher lists them.
#[tauri::command]
#[specta::specta]
pub async fn installed_tools(tools: State<'_, Tools>) -> Result<Vec<InstalledTool>, CommandError> {
    Ok(tools.installed_tools().await)
}

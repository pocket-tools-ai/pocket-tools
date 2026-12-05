use std::sync::Arc;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tauri::State;

use crate::{
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    open_tools::OpenTools,
    tools::{self, InstalledTool, LoadedTools, ToolDraft},
};

#[tauri::command]
pub fn list_tools(files: State<'_, FileSystem>) -> Result<Vec<InstalledTool>, String> {
    tools::list(&files).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn create_tool(
    files: State<'_, FileSystem>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    draft: ToolDraft,
) -> Result<InstalledTool, String> {
    let created = tools::create_from_template(&files, &draft).map_err(|error| error.to_string())?;
    let first_draft = editing::first_draft_request(&draft);
    // A tool whose first draft failed is still the working template, so the
    // person lands in the obrador and can ask again.
    if let Err(error) = editing::change_tool(
        &files,
        &schema_validator,
        &sandbox,
        &loaded,
        &sessions,
        &created.id,
        &first_draft,
    )
    .await
    {
        eprintln!("The first draft of {} failed: {error}", created.name);
    }
    Ok(created)
}

#[tauri::command]
pub async fn delete_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<(), String> {
    sessions.end(&tool_id);
    open_tools.close(&tool_id).await;
    tools::uninstall(&files, &loaded, &tool_id).map_err(|error| error.to_string())
}

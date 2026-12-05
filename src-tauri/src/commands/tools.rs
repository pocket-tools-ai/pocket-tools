use node::Node;
use tauri::State;

use crate::{
    Engines,
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    tools::{self, InstalledTool, LoadedTools, ToolDraft},
};

#[tauri::command]
pub fn list_tools(files: State<'_, FileSystem>) -> Result<Vec<InstalledTool>, String> {
    tools::list(&files).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn create_tool(
    files: State<'_, FileSystem>,
    engines: State<'_, Engines>,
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
        &engines,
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
pub fn delete_tool(
    files: State<'_, FileSystem>,
    node: State<'_, Node>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    tool_id: String,
) -> Result<(), String> {
    sessions.end(&tool_id);
    tools::uninstall(&files, &node, &loaded, &tool_id).map_err(|error| error.to_string())
}

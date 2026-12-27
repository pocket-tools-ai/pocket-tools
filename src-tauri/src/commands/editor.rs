//! The `attempt_*` commands are what the coding model's tools do; the interface runs the
//! agent's loop.

use serde_json::Value;
use tauri::State;
use tool::{OpHash, ToolId};
use tool_editor::RenderOutcome;

use super::{CommandError, run_and_report_changed_tools};
use crate::{
    changed::{Changed, WithWhatChanged},
    editors::{
        AgentRequest, AttemptStart, ChangedToolInfo, CommitOutcome, Editors, OpenedEditor,
        ShownDraft,
    },
    github_repositories::{GithubRepositories, join_folder},
};
use tools_runtime::ToolsRuntime;

async fn run_and_report_changed_tools_and_draft<T, E>(
    tools: &ToolsRuntime,
    editors: &Editors,
    editor_id: &str,
    work: impl Future<Output = Result<T, E>>,
) -> Result<WithWhatChanged<T>, CommandError>
where
    CommandError: From<E>,
{
    let shown_draft = || Some(editors.get(editor_id).ok()?.shown_draft());
    let draft = shown_draft();
    let WithWhatChanged { value, mut changed } = run_and_report_changed_tools(tools, work).await?;
    if shown_draft() != draft {
        changed.push(Changed::Draft {
            editor_id: editor_id.to_string(),
        });
    }
    Ok(WithWhatChanged { value, changed })
}

#[tauri::command]
#[specta::specta]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors.open(&tools, tool_id).await?)
}

/// Not one of this device's tools until `create_tool`.
#[tauri::command]
#[specta::specta]
pub async fn create_in_editor(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    name: String,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors.create(&tools, &name).await?)
}

#[tauri::command]
#[specta::specta]
pub fn draft(editors: State<'_, Editors>, editor_id: String) -> Result<ShownDraft, CommandError> {
    Ok(editors.get(&editor_id)?.shown_draft())
}

#[tauri::command]
#[specta::specta]
pub async fn rename_draft(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    name: String,
) -> Result<WithWhatChanged<String>, CommandError> {
    let renaming = async { editors.get(&editor_id)?.rename(&name).await };
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, renaming).await
}

/// Takes the place of a request before that did not finish.
#[tauri::command]
#[specta::specta]
pub async fn attempt_begin(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    asked: AgentRequest,
) -> Result<WithWhatChanged<AttemptStart>, CommandError> {
    let beginning = async { editors.get(&editor_id)?.begin_attempt(&tools, asked).await };
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, beginning).await
}

/// In the commands below `other_tool` is one of these, and `None` the tool being edited.
#[tauri::command]
#[specta::specta]
pub async fn attempt_list_tools(
    editors: State<'_, Editors>,
    editor_id: String,
) -> Result<String, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| Ok(attempt.list_tools()))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_list_files(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
) -> Result<String, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.list_files(other_tool))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_read_file(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
    path: String,
) -> Result<String, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.read_file(other_tool, &path))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_list_repository_files(
    editors: State<'_, Editors>,
    github: State<'_, GithubRepositories>,
    editor_id: String,
    repository: String,
    folder: Option<String>,
) -> Result<String, CommandError> {
    let listing = github.list(&repository, folder.as_deref());
    Ok(editors.get(&editor_id)?.wait_for_attempt(listing).await??)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_read_repository_file(
    editors: State<'_, Editors>,
    github: State<'_, GithubRepositories>,
    editor_id: String,
    repository: String,
    path: String,
) -> Result<String, CommandError> {
    let reading = github.read(&repository, &path);
    Ok(editors.get(&editor_id)?.wait_for_attempt(reading).await??)
}

/// `paths` are inside `folder`; without them, all of it is copied.
#[tauri::command]
#[specta::specta]
pub async fn attempt_copy_from_repository(
    editors: State<'_, Editors>,
    github: State<'_, GithubRepositories>,
    editor_id: String,
    repository: String,
    folder: Option<String>,
    paths: Option<Vec<String>>,
    to: Option<String>,
) -> Result<String, CommandError> {
    let folder = folder.unwrap_or_default();
    let downloading = github.files(&repository, &folder, paths.as_deref());
    let files = editors
        .get(&editor_id)?
        .wait_for_attempt(downloading)
        .await??;
    let to = to.unwrap_or_default();
    let copied = files
        .into_iter()
        .map(|(path, contents)| (join_folder(&to, &path), contents))
        .collect();
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.add_copied_files(copied))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_write_file(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
    path: String,
    contents: String,
) -> Result<(), CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.write_file(other_tool, &path, &contents))
        .await?)
}

/// `old` must be in the file exactly once.
#[tauri::command]
#[specta::specta]
pub async fn attempt_edit_file(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
    path: String,
    old: String,
    replacement: String,
) -> Result<(), CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.edit_file(other_tool, &path, &old, &replacement))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_delete_file(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
    path: String,
) -> Result<(), CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.delete_file(other_tool, &path))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_try_function(
    editors: State<'_, Editors>,
    editor_id: String,
    other_tool: Option<ToolId>,
    function_name: String,
    input: Value,
) -> Result<String, CommandError> {
    let editor = editors.get(&editor_id)?;
    let output = editor
        .try_function(other_tool, &function_name, input)
        .await?;
    Ok(output.to_string())
}

/// `page` is what the interface found when it rendered the attempt's files.
#[tauri::command]
#[specta::specta]
pub async fn attempt_check(
    editors: State<'_, Editors>,
    editor_id: String,
    page: RenderOutcome,
) -> Result<String, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.check(page).await)
        .await?)
}

/// Saves rendering the page for `attempt_failing_check` when nothing changed.
#[tauri::command]
#[specta::specta]
pub async fn attempt_is_unchecked(
    editors: State<'_, Editors>,
    editor_id: String,
) -> Result<bool, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| Ok(attempt.is_unchecked()))
        .await?)
}

/// `None` if it passes, or nothing changed since it last did.
#[tauri::command]
#[specta::specta]
pub async fn attempt_failing_check(
    editors: State<'_, Editors>,
    editor_id: String,
    page: RenderOutcome,
) -> Result<Option<String>, CommandError> {
    let editor = editors.get(&editor_id)?;
    Ok(editor
        .work_on_attempt(async |attempt| attempt.failing_check(page).await)
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_commit(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<CommitOutcome>, CommandError> {
    let committing = async { editors.get(&editor_id)?.commit().await };
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, committing).await
}

#[tauri::command]
#[specta::specta]
pub async fn attempt_abort(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let dropping = async {
        if let Ok(editor) = editors.get(&editor_id) {
            editor.drop_attempt();
        }
        Ok::<_, CommandError>(())
    };
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, dropping).await
}

#[tauri::command]
#[specta::specta]
pub fn conversation(
    editors: State<'_, Editors>,
    editor_id: String,
) -> Result<Option<Value>, CommandError> {
    Ok(editors.get(&editor_id)?.stored_conversation())
}

#[tauri::command]
#[specta::specta]
pub fn keep_conversation(
    editors: State<'_, Editors>,
    editor_id: String,
    conversation: Option<Value>,
) -> Result<(), CommandError> {
    editors.get(&editor_id)?.store_conversation(conversation);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn create_tool(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    summary: String,
) -> Result<WithWhatChanged<ToolId>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.create_tool(&tools, &summary).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

#[tauri::command]
#[specta::specta]
pub async fn publish_new_version(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    summary: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.publish_new_version(&tools, &summary).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    summary: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.create_change_request(&tools, &summary).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// Someone else's tool, changed for this person alone: nothing goes to its author.
#[tauri::command]
#[specta::specta]
pub async fn customize_tool(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done =
        editors.close_once_handed_in(&editor_id, async |editor| editor.customize(&tools).await);
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

#[tauri::command]
#[specta::specta]
pub async fn accept_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    summary: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.accept_change_request(&tools, &summary).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

#[tauri::command]
#[specta::specta]
pub async fn save_other_tools(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
    summary: String,
) -> Result<WithWhatChanged<Vec<ChangedToolInfo>>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.save_other_tools(&tools, &summary).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

#[tauri::command]
#[specta::specta]
pub async fn discard_editing(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let discarding = async {
        editors.discard(&editor_id);
        Ok::<_, CommandError>(())
    };
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, discarding).await
}

#[tauri::command]
#[specta::specta]
pub async fn open_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    change_request: OpHash,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors
        .open_change_request(&tools, tool_id, change_request)
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn decline_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let declining = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.decline_change_request(&tools).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, declining).await
}

//! What the tool editor's screen asks for. The interface runs the coding
//! agent's loop; the `attempt_*` commands are what the model's tools do,
//! on the attempt at the request that runs.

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

/// Answers with what `work` gives and what it changed: of the tools, and of
/// the draft as it is shown.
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

/// Starts editing the tool, on a draft of the version this device runs and
/// a copy of its data.
#[tauri::command]
#[specta::specta]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors.open(&tools, tool_id).await?)
}

/// Starts editing a blank tool called `name`, which becomes a tool when the
/// person is done.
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

/// Gives the draft another name, without asking the coding agent. Resolves
/// with the name as it was kept.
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

/// Begins what is asked of the coding agent on a copy of the draft, in
/// place of anything asked before that did not finish. Resolves with what
/// the coding model is sent first.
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

/// The person's other tools, and the functions each has and calls. In the
/// commands after it, `other_tool` is one of them by its id, or nothing for
/// the tool being edited.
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

/// Every file of the tool, with its size.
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

/// What there is in a public repository on GitHub, or in a folder of it.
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

/// Copies what is in a folder of a repository, or only `paths` of it, into
/// the folder `to` of the tool. Resolves with the tool's files.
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

/// Replaces the one place `old` is in the file with `replacement`.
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

/// Runs the code of `functions/<function_name>/` on made-up data. Resolves with
/// its output, for the coding model.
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

/// Runs every check a tool must pass on the attempt, with `page`, what the
/// interface found when it rendered the attempt's files. Resolves with the
/// report, for the coding model; fails with `stopped` if the attempt is
/// dropped meanwhile.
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

/// Whether the attempt changed anything since the check last passed: only
/// then is there anything for `attempt_failing_check` to render.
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

/// What to tell the coding model when what its attempt changed does not
/// pass the check, with `page` as `attempt_check` takes it; nothing if it
/// passes, or nothing changed.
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

/// The request finished: the attempt's files become the draft's.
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

/// Drops the attempt at the request that runs: nothing of it stays, and a
/// tool still at work on it stops.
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

/// What the interface kept of the editor's conversation, which lasts as
/// long as the draft.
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

/// The person is done with a tool that began from nothing: creates it, closes
/// the editor and resolves with its id.
#[tauri::command]
#[specta::specta]
pub async fn create_tool(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<ToolId>, CommandError> {
    let done =
        editors.close_once_handed_in(&editor_id, async |editor| editor.create_tool(&tools).await);
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// The person is done with a tool of their own: publishes the draft as its
/// newest version, and closes the editor.
#[tauri::command]
#[specta::specta]
pub async fn publish_new_version(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.publish_new_version(&tools).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// The person is done with someone else's tool: asks its author for the
/// draft, and closes the editor.
#[tauri::command]
#[specta::specta]
pub async fn create_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.create_change_request(&tools).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// Accepts the change request the editor tries, as the draft has it, and
/// closes the editor.
#[tauri::command]
#[specta::specta]
pub async fn accept_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<()>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.accept_change_request(&tools).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// The person is done with a draft that changed nothing but other tools: saves
/// those, closes the editor and resolves with the ones it saved.
#[tauri::command]
#[specta::specta]
pub async fn save_other_tools(
    editors: State<'_, Editors>,
    tools: State<'_, ToolsRuntime>,
    editor_id: String,
) -> Result<WithWhatChanged<Vec<ChangedToolInfo>>, CommandError> {
    let done = editors.close_once_handed_in(&editor_id, async |editor| {
        editor.save_other_tools(&tools).await
    });
    run_and_report_changed_tools_and_draft(&tools, &editors, &editor_id, done).await
}

/// Drops the draft and the copy of the data it ran on.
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

/// Starts trying a change request on the tool, as its author: a draft that is
/// the request brought onto the newest version, on a copy of the tool's
/// data.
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

/// Turns down the change request the editor tries, and closes the editor.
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

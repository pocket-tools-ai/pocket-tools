//! What the tool editor's screen asks for. The voice model's two calls end
//! up here, as `request_change` and `ask_question`.

use tauri::{AppHandle, State};
use tool::{NetworkId, OpHash};

use super::{CommandError, changing_tools};
use crate::{
    changed::{Changed, Mutated, tell},
    editors::{Editors, Finished, OpenedEditor, Resolved, ShownDraft},
    renders::PageShown,
    tools::Tools,
};

/// Whether a command asks the coding model, whose cost the agent gateway
/// takes from the plan of whoever is signed in.
#[derive(PartialEq)]
enum Model {
    Asked,
    NotAsked,
}

/// Answers with what `work` gives and what it changed: of the tools, of the
/// draft as it is shown, and of the credits left if it asked the model.
async fn editing<T, E>(
    app: &AppHandle,
    tools: &Tools,
    editors: &Editors,
    editor_id: &str,
    model: Model,
    work: impl Future<Output = Result<T, E>>,
) -> Result<Mutated<T>, CommandError>
where
    CommandError: From<E>,
{
    let draft = editors.draft(editor_id).ok();
    let Mutated { value, mut changed } = changing_tools(tools, work).await?;
    let mut only_here = Vec::new();
    if editors.draft(editor_id).ok() != draft {
        only_here.push(Changed::Draft {
            editor_id: editor_id.to_string(),
        });
    }
    if model == Model::Asked {
        only_here.push(Changed::Credits);
    }
    tell(app, &only_here);
    changed.extend(only_here);
    Ok(Mutated { value, changed })
}

/// Starts editing the tool, on a draft of the version this device runs and
/// a copy of its data.
#[tauri::command]
#[specta::specta]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors.open(&tools, tool_id).await?)
}

/// Starts editing a blank tool called `name`, which becomes a tool when the
/// person is done.
#[tauri::command]
#[specta::specta]
pub async fn create_in_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    name: String,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors.create(&tools, &name).await?)
}

#[tauri::command]
#[specta::specta]
pub fn draft(editors: State<'_, Editors>, editor_id: String) -> Result<ShownDraft, CommandError> {
    Ok(editors.draft(&editor_id)?)
}

/// Gives the draft another name, without asking the coding agent. Resolves
/// with the name as it was kept.
#[tauri::command]
#[specta::specta]
pub async fn rename_draft(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
    name: String,
) -> Result<Mutated<String>, CommandError> {
    let renaming = editors.rename(&editor_id, &name);
    editing(
        &app,
        &tools,
        &editors,
        &editor_id,
        Model::NotAsked,
        renaming,
    )
    .await
}

/// Has the coding agent change the draft as asked. Resolves once the change
/// passes every check, with what to tell the person; fails with `stopped`
/// if `stop_request` cut it short, and the draft is then as it was.
#[tauri::command]
#[specta::specta]
pub async fn request_change(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
    request: String,
) -> Result<Mutated<tool_editor::Change>, CommandError> {
    let changing = editors.request_change(&editor_id, &request);
    editing(&app, &tools, &editors, &editor_id, Model::Asked, changing).await
}

/// Has the coding agent answer a question about the tool, changing nothing.
#[tauri::command]
#[specta::specta]
pub async fn ask_question(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
    question: String,
) -> Result<Mutated<String>, CommandError> {
    let asking = editors.ask(&editor_id, &question);
    editing(&app, &tools, &editors, &editor_id, Model::Asked, asking).await
}

/// Stops the change or the question that runs in the editor.
#[tauri::command]
#[specta::specta]
pub fn stop_request(editors: State<'_, Editors>, editor_id: String) {
    editors.stop(&editor_id);
}

/// The person is done: the draft becomes one edit of the tool, or a new
/// tool. Resolves with what became of it, or nothing if nothing was changed.
#[tauri::command]
#[specta::specta]
pub async fn finish_editing(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Mutated<Option<Finished>>, CommandError> {
    let finishing = editors.finish(&tools, &editor_id);
    editing(
        &app,
        &tools,
        &editors,
        &editor_id,
        Model::NotAsked,
        finishing,
    )
    .await
}

/// Drops the draft and the copy of the data it ran on.
#[tauri::command]
#[specta::specta]
pub async fn discard_editing(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Mutated<()>, CommandError> {
    let discarding = async {
        editors.discard(&editor_id);
        Ok::<_, CommandError>(())
    };
    editing(
        &app,
        &tools,
        &editors,
        &editor_id,
        Model::NotAsked,
        discarding,
    )
    .await
}

/// Starts trying a change request on the tool, as its author: a draft that is
/// the request brought onto the newest version, on a copy of the tool's
/// data.
#[tauri::command]
#[specta::specta]
pub async fn open_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    change_request: OpHash,
) -> Result<OpenedEditor, CommandError> {
    Ok(editors
        .open_change_request(&tools, tool_id, change_request)
        .await?)
}

/// Has the coding agent bring over what a change request and the newest
/// version both changed: the first change of an editor trying a request.
#[tauri::command]
#[specta::specta]
pub async fn resolve_conflicts(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Mutated<Resolved>, CommandError> {
    let resolving = editors.resolve(&editor_id);
    editing(&app, &tools, &editors, &editor_id, Model::Asked, resolving).await
}

/// Turns down the change request the editor tries, and closes the editor.
#[tauri::command]
#[specta::specta]
pub async fn decline_change_request(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Mutated<()>, CommandError> {
    let declining = editors.decline(&tools, &editor_id);
    editing(
        &app,
        &tools,
        &editors,
        &editor_id,
        Model::NotAsked,
        declining,
    )
    .await
}

/// Has the coding agent tell the author what the change request the editor
/// tries does, from its files. Changes nothing.
#[tauri::command]
#[specta::specta]
pub async fn describe_change_request(
    app: AppHandle,
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Mutated<String>, CommandError> {
    let describing = editors.describe(&editor_id);
    editing(&app, &tools, &editors, &editor_id, Model::Asked, describing).await
}

/// What the interface found when it rendered a draft for the coding
/// agent's check, as `request` asked.
#[tauri::command]
#[specta::specta]
pub fn draft_rendered(editors: State<'_, Editors>, request: u64, page: PageShown) {
    editors.render_answered(request, page);
}

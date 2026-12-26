//! The tool editor on this device. Each open editor has its draft of the
//! tool's files, the coding agent's attempt at the request that runs, and
//! a simulated backend the draft runs on: a copy of the tool's data, judged
//! by the draft's rules, that nothing leaves. The interface runs the coding
//! agent's loop and has the attempt do what the model asks for; the
//! attempt's files become the draft's once the request finishes, and an
//! attempt dropped leaves nothing. When the person is done the draft
//! becomes an edit of the tool, or, if the editor began from nothing, a new
//! tool of this device's.

mod editor;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};
use tool::{
    BundleHash, OpHash, Problem, Tool, ToolBundle, ToolId,
    api::{Access, Member},
};
use tool_editor::{
    AttemptError, ChangedTool, Draft, OtherTool, SimulatedBackend, SimulatedBackendError,
    blank_tool_files,
};
use tool_store::Database;

pub use editor::Editor;
use editor::{EditTarget, TriedRequest};
use tools_runtime::{ChangeRequestBundles, ToolsRuntime, ToolsRuntimeError, run_blocking};

#[derive(thiserror::Error, Debug)]
pub enum EditorsError {
    #[error("that tool editor is not open")]
    NotEditing,
    #[error("nothing is being asked of the coding agent in this editor")]
    NoAttempt,
    #[error("stopped")]
    Stopped,
    #[error("{0}")]
    Refused(String),
    /// Another tool that changes with the draft, by its name.
    #[error("{0} has changed since: ask for it again")]
    ToolChangedSince(String),
    #[error(transparent)]
    Attempt(#[from] AttemptError),
    #[error(transparent)]
    Manifest(#[from] Problem),
    #[error(transparent)]
    SimulatedBackend(#[from] SimulatedBackendError),
    #[error(transparent)]
    Tools(#[from] ToolsRuntimeError),
}

/// Whose draft an editor's is, which decides what being done makes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EditorMode {
    /// A tool that begins here, from nothing.
    Creating,
    /// The author's own tool.
    Editing,
    /// Someone else's tool: what is done here is suggested to its author.
    Suggesting,
    /// A change request its author tries, to accept or decline.
    TryingRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpenedEditor {
    pub editor_id: String,
    pub mode: EditorMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownDraft {
    pub name: String,
    /// Other than what the editor opened on, also when only renamed.
    pub changed: bool,
    /// A tool made from nothing that nothing was made of yet: the editor
    /// asks which tool it will be.
    pub blank: bool,
    /// Its files, which the draft is shown anew from each time they change.
    pub files: BundleHash,
    /// The files a change request being tried and the newest version both
    /// changed, still for the coding agent to bring over.
    pub conflicts: Vec<String>,
    /// The person's other tools that change with this one, for it to call
    /// their functions.
    pub changed_tools: Vec<ChangedToolInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangedToolInfo {
    pub name: String,
    /// Someone else's gets a change request.
    pub is_author: bool,
}

impl ChangedToolInfo {
    fn of(changed: &ChangedTool) -> Self {
        let OtherTool { tool, is_author } = changed.before();
        ChangedToolInfo {
            name: tool.name().to_string(),
            is_author: *is_author,
        }
    }
}

/// What the interface asks the coding agent.
#[derive(Clone, Debug, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AgentRequest {
    Change {
        request: String,
    },
    Question {
        question: String,
    },
    /// What the change request the editor tries does, from its files.
    Description,
    /// The change request's side of the files it and the newest version
    /// both changed, brought into the draft. Only once: they are then as
    /// the newest version has them, unless this finishes.
    Resolution,
}

/// What the coding model is sent first for a request: its instructions,
/// and the request with what it needs to begin.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AttemptStart {
    pub instructions: String,
    pub opening: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct CommitOutcome {
    /// Whether the draft is other than before.
    pub changed: bool,
}

/// Every tool editor open on this device.
#[derive(Default)]
pub struct Editors {
    open_editors: Mutex<HashMap<String, Arc<Editor>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("nothing panics while holding it")
}

fn tool_name(asked: &str) -> Result<String, EditorsError> {
    tool::tool_name(asked).ok_or_else(|| EditorsError::Refused("a tool needs a name".to_string()))
}

async fn compiled(files: ToolBundle) -> Result<Arc<Tool>, EditorsError> {
    let tool = run_blocking(move || Ok(files.compile()?)).await?;
    Ok(Arc::new(tool))
}

impl Editors {
    pub fn get(&self, editor_id: &str) -> Result<Arc<Editor>, EditorsError> {
        let editor = locked(&self.open_editors).get(editor_id).cloned();
        editor.ok_or(EditorsError::NotEditing)
    }

    fn add(&self, editor: Editor) -> OpenedEditor {
        let editor_id = uuid::Uuid::new_v4().to_string();
        let mode = editor.mode();
        locked(&self.open_editors).insert(editor_id.clone(), Arc::new(editor));
        OpenedEditor { editor_id, mode }
    }

    /// If `hand_in` fails the editor stays open, to try again or discard.
    pub async fn close_once_handed_in<T>(
        &self,
        editor_id: &str,
        hand_in: impl AsyncFnOnce(&Editor) -> Result<T, EditorsError>,
    ) -> Result<T, EditorsError> {
        let editor = self.get(editor_id)?;
        let handed_in = hand_in(&editor).await?;
        self.discard(editor_id);
        Ok(handed_in)
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data.
    pub async fn open(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
    ) -> Result<OpenedEditor, EditorsError> {
        self.open_on(tools, tool_id, None).await
    }

    /// Starts trying a change request on the tool, as its author: the draft
    /// is the request brought onto the newest version, on a copy of the
    /// tool's data.
    pub async fn open_change_request(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<OpenedEditor, EditorsError> {
        let bundles = tools
            .change_request_bundles(tool_id, change_request)
            .await?;
        let tried = TriedRequest {
            hash: change_request,
            bundles,
        };
        self.open_on(tools, tool_id, Some(tried)).await
    }

    async fn open_on(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
        change_request: Option<TriedRequest>,
    ) -> Result<OpenedEditor, EditorsError> {
        let running = tools.compiled_tool(tool_id).await?;
        let me = tools.me()?;
        let data = tools.copy_tool_data(tool_id).await?;
        let mut backend = SimulatedBackend::new(me, running.clone(), data.store)?;
        for (topic_id, mut members) in data.members {
            // A private topic whose members are not at hand: in the editor
            // the person may still try everything in it.
            if members.is_empty() {
                members.push(Member {
                    member: me,
                    access: Access::Manage,
                });
            }
            backend.set_members(topic_id, members);
        }
        let mut draft = Draft::of(running.clone());
        let target = match change_request {
            Some(tried) => {
                let ChangeRequestBundles {
                    merge_base,
                    requested,
                } = &tried.bundles;
                let merged = tool_editor::merge(merge_base, running.bundle(), requested);
                draft = draft.with_files(&merged.files);
                // Until its conflicts are resolved it may not compile: it then
                // runs on the version's rules.
                if let Ok(next) = compiled(draft.next_version()).await {
                    backend.switch_to_version(next)?;
                }
                EditTarget::ChangeRequest {
                    tried,
                    conflicts: Mutex::new(merged.conflicts),
                }
            }
            None if tools.is_author(&running)? => EditTarget::Own,
            None => EditTarget::SomeoneElses,
        };
        Ok(self.add(Editor::new(target, draft, backend)))
    }

    /// Starts editing a tool this device makes now: a blank one called
    /// `name`, with no data. Nothing of it leaves the editor until the
    /// person is done, which publishes its first version.
    pub async fn create(
        &self,
        tools: &ToolsRuntime,
        name: &str,
    ) -> Result<OpenedEditor, EditorsError> {
        let made = compiled(tools.add_genesis_by_this_device(blank_tool_files(&tool_name(name)?))?)
            .await?;
        let no_data = Database::open_in_memory().map_err(SimulatedBackendError::from)?;
        let backend = SimulatedBackend::new(tools.me()?, made.clone(), no_data)?;
        // A tool made from nothing begins with a name for the time being.
        let draft = Draft::of_a_new_tool(made).with_placeholder_name();
        Ok(self.add(Editor::new(EditTarget::New, draft, backend)))
    }

    /// Drops the editor's draft, its data and everything said.
    pub fn discard(&self, editor_id: &str) {
        let closed = locked(&self.open_editors).remove(editor_id);
        if let Some(editor) = closed {
            editor.drop_attempt();
        }
    }
}

#[cfg(test)]
mod tests;

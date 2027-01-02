//! A draft runs on a simulated backend, a copy of the tool's data that nothing leaves. The
//! coding agent works on an attempt, whose files become the draft's once the request finishes.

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
    AttemptError, Draft, SimulatedBackend, SimulatedBackendError, SimulatedGroup, blank_tool_files,
};
use tool_store::Database;

pub use editor::Editor;
use editor::{EditTarget, MergedIn};
use tools_runtime::{
    BundlesToMerge, GroupCopy, ToolToEdit, ToolsRuntime, ToolsRuntimeError, run_blocking,
};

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
    #[error(transparent)]
    Attempt(#[from] AttemptError),
    #[error(transparent)]
    Manifest(#[from] Problem),
    #[error(transparent)]
    SimulatedBackend(#[from] SimulatedBackendError),
    #[error(transparent)]
    Tools(#[from] ToolsRuntimeError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EditorMode {
    Creating,
    /// The person's own tool.
    Editing,
    /// Someone else's tool: the author gets the changes as a change request, and they
    /// run for nobody until they are accepted.
    Proposing,
    /// A change request to the person's own tool.
    TryingRequest,
    /// Two versions of the person's own tool, published at once by two of its authors.
    Merging,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OpenedEditor {
    pub editor_id: String,
    pub mode: EditorMode,
    /// None for a tool being created: it is not one of this device's yet.
    pub tool_id: Option<ToolId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownDraft {
    pub name: String,
    /// Also when only renamed.
    pub changed: bool,
    /// Being created, and nothing made of it yet.
    pub blank: bool,
    /// It doesn't compile in this version of the app, and no change repaired it yet.
    pub broken: bool,
    /// Changes whenever the draft must be shown anew.
    pub files_hash: BundleHash,
    /// Files that both the change request, or the other author's version, and the one this
    /// device runs changed, not resolved yet.
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AgentRequest {
    Change {
        request: String,
    },
    Question {
        question: String,
    },
    /// What the change request the editor tries does, told in `language`, the name of
    /// the person's (such as "Catalan"): nothing they wrote says which it is.
    Description {
        language: String,
    },
    /// What the person changed in someone else's tool, for its author, who will get it as a
    /// change request, told in `language` as `Description` is.
    Summary {
        language: String,
    },
    /// What is wrong with a broken tool and how it would be repaired, told in `language` as
    /// `Description` is.
    Diagnosis {
        language: String,
    },
    /// Brings the change request's side of the conflicts into the draft. Only once: if this does
    /// not finish, they stay as the newest version has them.
    Resolution,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AttemptStart {
    pub instructions: String,
    pub opening: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct CommitOutcome {
    pub changed: bool,
}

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
        let (mode, tool_id) = (editor.mode(), editor.installed_tool_id());
        locked(&self.open_editors).insert(editor_id.clone(), Arc::new(editor));
        OpenedEditor {
            editor_id,
            mode,
            tool_id,
        }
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

    pub async fn open(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
    ) -> Result<OpenedEditor, EditorsError> {
        tools.try_to_move_to_newest_version(tool_id).await;
        self.open_on(tools, tool_id, None).await
    }

    pub async fn open_change_request(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<OpenedEditor, EditorsError> {
        tools.try_to_move_to_newest_version(tool_id).await;
        let bundles = tools
            .change_request_bundles(tool_id, change_request)
            .await?;
        let merged_in = MergedIn::ChangeRequest(change_request);
        self.open_on(tools, tool_id, Some((merged_in, bundles)))
            .await
    }

    /// The person's tool has two newest versions: this one's draft has the changes of both.
    pub async fn open_merge(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
    ) -> Result<OpenedEditor, EditorsError> {
        let (other, bundles) = tools.versions_to_merge(tool_id).await?;
        let merged_in = MergedIn::OtherVersion(other);
        self.open_on(tools, tool_id, Some((merged_in, bundles)))
            .await
    }

    async fn open_on(
        &self,
        tools: &ToolsRuntime,
        tool_id: ToolId,
        to_merge: Option<(MergedIn, BundlesToMerge)>,
    ) -> Result<OpenedEditor, EditorsError> {
        let ToolToEdit {
            tool: running,
            problems,
        } = tools.tool_to_edit(tool_id).await?;
        let me = tools.me()?;
        let data = tools.copy_tool_data(tool_id).await?;
        let mut backend = SimulatedBackend::new(me, running.clone(), data.store)?;
        for GroupCopy {
            id,
            is_private,
            mut members,
        } in data.groups
        {
            // Its members are not at hand: in the editor the person may still try
            // everything in it.
            if members.is_empty() {
                members.push(Member {
                    member: me,
                    access: Access::Manage,
                });
            }
            let group = SimulatedGroup {
                is_private,
                members,
            };
            backend.set_group(id, group);
        }
        let mut draft = Draft::of(running.clone()).with_problems(problems);
        let target = match to_merge {
            Some((merged_in, bundles)) => {
                let BundlesToMerge { merge_base, other } = &bundles;
                let merged = tool_editor::merge(merge_base, running.bundle(), other);
                draft = draft.with_files(&merged.files);
                // With conflicts it may not compile: until then it runs on the version's
                // rules.
                if let Ok(next) = compiled(draft.next_version()).await {
                    backend.switch_to_version(next)?;
                    draft = draft.with_problems(Vec::new());
                }
                EditTarget::Merge {
                    merged_in,
                    bundles,
                    conflicts: Mutex::new(merged.conflicts),
                }
            }
            None if tools.is_author(&running)? => EditTarget::Authored,
            None => EditTarget::SomeoneElses {
                authors_version: running,
            },
        };
        Ok(self.add(Editor::new(
            target,
            draft,
            backend,
            tools.preferred_languages(),
        )))
    }

    pub async fn create(
        &self,
        tools: &ToolsRuntime,
        name: &str,
    ) -> Result<OpenedEditor, EditorsError> {
        let made = compiled(tools.add_genesis_by_this_device(blank_tool_files(&tool_name(name)?))?)
            .await?;
        let no_data = Database::open_in_memory().map_err(SimulatedBackendError::from)?;
        let backend = SimulatedBackend::new(tools.me()?, made.clone(), no_data)?;
        let draft = Draft::of_a_new_tool(made).with_placeholder_name();
        Ok(self.add(Editor::new(
            EditTarget::New,
            draft,
            backend,
            tools.preferred_languages(),
        )))
    }

    pub fn discard(&self, editor_id: &str) {
        let closed = locked(&self.open_editors).remove(editor_id);
        if let Some(editor) = closed {
            editor.drop_attempt();
        }
    }
}

#[cfg(test)]
mod tests;

//! A draft runs on a simulated backend, a copy of the tool's data that nothing leaves. The
//! coding agent works on an attempt, whose files become the draft's once the request finishes.

mod editor;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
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
    /// The other tool's name.
    #[error("{0} has changed since: ask for it again")]
    ToolChangedSince(String),
    /// The other tool's name.
    #[error("{0} has a customization to merge first: open it and merge it")]
    CustomizationToMergeFirst(String),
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
    /// Someone else's tool, whose author can get the customization as a change
    /// request too.
    Customizing,
    /// The person's customization of someone else's tool, which diverged, being
    /// merged onto the author's newer version.
    MergingCustomization,
    /// A change request to the person's own tool.
    TryingRequest,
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
    /// Changes whenever the draft must be shown anew.
    pub files_hash: BundleHash,
    /// Files that both the change request, or the customization, and the newest
    /// version changed, not resolved yet.
    pub conflicts: Vec<String>,
    /// It, or someone else's tool it changes, has other rules: those are everyone's,
    /// so it can only be proposed.
    pub changes_rules: bool,
    pub changed_other_tools: Vec<ChangedToolInfo>,
    /// So the merge is not asked for again when the editor shows again, after
    /// saving it failed.
    pub customization_is_merged: bool,
    /// Of its own: saving the merge then proposes it too, in their place.
    pub customization_has_waiting_proposals: bool,
    /// Another of the person's devices made the customization, whose files never
    /// came here: what this one saves takes its place.
    pub replaces_customization_from_another_device: bool,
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
    /// What the person changed, for the author of each tool that will get it as a change
    /// request, told in `language` as `Description` is.
    Summary {
        language: String,
    },
    /// Brings the change request's side of the conflicts into the draft. Only once: if this does
    /// not finish, they stay as the newest version has them.
    Resolution,
    /// Merges the customization onto the author's newer version, told in `language` as
    /// `Description` is.
    CustomizationMerge {
        language: String,
    },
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
        self.open_on(tools, tool_id, None).await
    }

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
        // Brought along first: the draft begins from what runs once it is.
        let merging = match change_request {
            Some(_) => None,
            None => tools.customization_to_merge(tool_id).await?,
        };
        let running = tools.compiled_tool(tool_id).await?;
        let me = tools.me()?;
        let data = tools.copy_tool_data(tool_id).await?;
        let mut backend = SimulatedBackend::new(me, running.clone(), data.store)?;
        for (topic_id, mut members) in data.members {
            // Its members are not at hand: in the editor the person may still try
            // everything in it.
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
                // With conflicts it may not compile: until then it runs on the version's
                // rules.
                if let Ok(next) = compiled(draft.next_version()).await {
                    backend.switch_to_version(next)?;
                }
                EditTarget::ChangeRequest {
                    tried,
                    conflicts: Mutex::new(merged.conflicts),
                }
            }
            None if tools.is_author(&running)? => EditTarget::Own,
            None => match merging {
                Some(merging) => {
                    let authors_version = merging.authors_version.clone();
                    draft = Draft::of(authors_version).with_files(&merging.merged.files);
                    // Until it is merged it may not compile: meanwhile it runs on
                    // the author's version.
                    if let Ok(next) = compiled(draft.next_version()).await {
                        backend.switch_to_version(next)?;
                    }
                    EditTarget::MergingCustomization {
                        _authors_version_kept: tools
                            .keep_bundle_while_held(&merging.authors_version)
                            .await?,
                        merging: Box::new(merging),
                        is_merged: AtomicBool::new(false),
                    }
                }
                None => {
                    let authors_version = tools.compiled_authors_version(tool_id).await?;
                    EditTarget::SomeoneElses {
                        _authors_version_kept: tools
                            .keep_bundle_while_held(&authors_version)
                            .await?,
                        authors_version,
                        edited_from: running.bundle().hash(),
                        replaces_customization_from_another_device: tools
                            .has_customization_from_another_device(tool_id)
                            .await,
                    }
                }
            },
        };
        Ok(self.add(Editor::new(target, draft, backend)))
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
        Ok(self.add(Editor::new(EditTarget::New, draft, backend)))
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

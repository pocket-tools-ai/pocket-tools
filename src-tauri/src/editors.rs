//! The tool editor on this device. Each open editor has its draft of the
//! tool's files, the coding agent's attempt at the request that runs, and
//! a simulated backend the draft runs on: a copy of the tool's data, judged
//! by the draft's rules, that nothing leaves. The interface runs the coding
//! agent's loop and has the attempt do what the model asks for; the
//! attempt's files become the draft's once the request finishes, and an
//! attempt dropped leaves nothing. When the person is done the draft
//! becomes an edit of the tool, or, if the editor began from nothing, a new
//! tool of this device's.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tool::api::{CallToOtherTools, NodeCall};
use tool::{
    BundleHash, NetworkId, OpHash, Problem, Tool, ToolBundle,
    api::{Access, Member},
};
use tool_editor::{
    AnswerWithEvents, Attempt, AttemptError, ChangedTool, Conflict, Draft, INSTRUCTIONS, OtherTool,
    Request, SimulatedBackend, SimulatedBackendError, blank,
};
use tool_store::Database;

use tools_runtime::{RequestBundles, ToolsRuntime, ToolsRuntimeError, run_blocking};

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
    pub is_mine: bool,
}

impl ChangedToolInfo {
    fn of(changed: &ChangedTool) -> Self {
        let OtherTool { tool, is_mine } = changed.before();
        ChangedToolInfo {
            name: tool.name().to_string(),
            is_mine: *is_mine,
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

struct TriedRequest {
    hash: OpHash,
    bundles: RequestBundles,
}

/// What an editor edits, which decides what being done makes of the draft.
enum EditTarget {
    New,
    Own(NetworkId),
    SomeoneElses(NetworkId),
    ChangeRequest {
        tool_id: NetworkId,
        tried: TriedRequest,
        conflicts: Mutex<Vec<Conflict>>,
    },
}

impl EditTarget {
    fn mode(&self) -> EditorMode {
        match self {
            EditTarget::New => EditorMode::Creating,
            EditTarget::Own(_) => EditorMode::Editing,
            EditTarget::SomeoneElses(_) => EditorMode::Suggesting,
            EditTarget::ChangeRequest { .. } => EditorMode::TryingRequest,
        }
    }

    fn tool_id(&self) -> Option<NetworkId> {
        match self {
            EditTarget::New => None,
            EditTarget::Own(tool_id)
            | EditTarget::SomeoneElses(tool_id)
            | EditTarget::ChangeRequest { tool_id, .. } => Some(*tool_id),
        }
    }
}

/// The copy of the simulated backend a render of an attempt runs on, and the
/// files it was made for.
type Rendered = Option<(BundleHash, SimulatedBackend)>;

/// The attempt at the request that runs, and what drops it: a tool still
/// at work on it then stops.
struct RunningAttempt {
    attempt: tokio::sync::Mutex<Attempt>,
    dropped: CancellationToken,
    /// What the draft was called meanwhile, which outlasts what the attempt
    /// calls it.
    renamed: Mutex<Option<String>>,
    rendered: tokio::sync::Mutex<Rendered>,
}

struct Session {
    target: EditTarget,
    draft: Mutex<Arc<Draft>>,
    running_attempt: Mutex<Option<Arc<RunningAttempt>>>,
    /// Kept with the draft for as long as it is, for the interface to show
    /// again: the interface's to say what it holds.
    conversation: Mutex<Option<Value>>,
    backend: tokio::sync::Mutex<SimulatedBackend>,
}

impl Session {
    fn running_attempt(&self) -> Result<Arc<RunningAttempt>, EditorsError> {
        locked(&self.running_attempt)
            .clone()
            .ok_or(EditorsError::NoAttempt)
    }

    /// Drops the attempt that runs, if one does.
    fn drop_attempt(&self) -> Option<Arc<RunningAttempt>> {
        let dropped = locked(&self.running_attempt).take()?;
        dropped.dropped.cancel();
        Some(dropped)
    }

    /// The tool that is edited, also before it is one of this device's.
    fn tool_id(&self) -> NetworkId {
        locked(&self.draft).tool_id()
    }

    /// Has the draft on show run on what the draft is now.
    async fn run_draft(&self) -> Result<(), EditorsError> {
        // The backend is held from before the draft is read, so whoever is
        // last leaves it on the newest.
        let mut backend = self.backend.lock().await;
        let next = locked(&self.draft).next_version();
        backend.use_tool(compiled(next).await?)?;
        Ok(())
    }

    /// The simulated backend that a render of the attempt's files runs on,
    /// made again whenever they change. The coding model sees what is on the
    /// screen, so it has only what the tool's scenarios write.
    async fn rendered<'a>(
        &self,
        running_attempt: &'a RunningAttempt,
    ) -> Result<tokio::sync::MutexGuard<'a, Rendered>, EditorsError> {
        let files = running_attempt.attempt.lock().await.files().clone();
        let hash = files.hash();
        let mut rendered = running_attempt.rendered.lock().await;
        if rendered.as_ref().map(|(made_for, _)| *made_for) != Some(hash) {
            let next = locked(&self.draft).next_version_of(files);
            let tool = compiled(next).await?;
            let backend =
                run_blocking(move || Ok(SimulatedBackend::with_scenario_data(tool))).await??;
            *rendered = Some((hash, backend));
        }
        Ok(rendered)
    }
}

/// Which of an editor's simulated backends answers the tool API: the one the
/// draft on show runs on, or the one a check's render runs on.
#[derive(Clone, Copy, Debug)]
pub enum DraftBackend {
    Shown,
    Rendered,
}

/// Every tool editor open on this device.
#[derive(Default)]
pub struct Editors {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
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

fn not_of_a_new_tool() -> EditorsError {
    EditorsError::Refused("this editor is of a tool that exists already".to_string())
}

fn not_of_ones_own_tool() -> EditorsError {
    EditorsError::Refused("this editor is not of a tool of this device's".to_string())
}

fn not_of_someone_elses_tool() -> EditorsError {
    EditorsError::Refused("this editor is not of someone else's tool".to_string())
}

fn not_trying_a_request() -> EditorsError {
    EditorsError::Refused("this editor is not trying a change request".to_string())
}

impl Editors {
    fn session(&self, editor_id: &str) -> Result<Arc<Session>, EditorsError> {
        let session = locked(&self.sessions).get(editor_id).cloned();
        session.ok_or(EditorsError::NotEditing)
    }

    fn start(&self, target: EditTarget, draft: Draft, backend: SimulatedBackend) -> OpenedEditor {
        let editor_id = uuid::Uuid::new_v4().to_string();
        let mode = target.mode();
        let session = Session {
            target,
            draft: Mutex::new(Arc::new(draft)),
            running_attempt: Mutex::default(),
            conversation: Mutex::default(),
            backend: tokio::sync::Mutex::new(backend),
        };
        locked(&self.sessions).insert(editor_id.clone(), Arc::new(session));
        OpenedEditor { editor_id, mode }
    }

    pub fn draft(&self, editor_id: &str) -> Result<ShownDraft, EditorsError> {
        let session = self.session(editor_id)?;
        let draft = locked(&session.draft).clone();
        let conflicts = match &session.target {
            EditTarget::ChangeRequest { conflicts, .. } => locked(conflicts)
                .iter()
                .map(|conflict| conflict.path.clone())
                .collect(),
            _ => Vec::new(),
        };
        let changed_tools: Vec<_> = draft.changed_tools().map(ChangedToolInfo::of).collect();
        Ok(ShownDraft {
            name: draft.name(),
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            files: draft.files().hash(),
            conflicts,
            changed_tools,
        })
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data.
    pub async fn open(
        &self,
        tools: &ToolsRuntime,
        tool_id: NetworkId,
    ) -> Result<OpenedEditor, EditorsError> {
        self.open_on(tools, tool_id, None).await
    }

    /// Starts trying a change request on the tool, as its author: the draft
    /// is the request brought onto the newest version, on a copy of the
    /// tool's data.
    pub async fn open_change_request(
        &self,
        tools: &ToolsRuntime,
        tool_id: NetworkId,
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
        tool_id: NetworkId,
        change_request: Option<TriedRequest>,
    ) -> Result<OpenedEditor, EditorsError> {
        let running = tools.get(tool_id).await?;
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
                let RequestBundles {
                    merge_base,
                    requested,
                } = &tried.bundles;
                let merged = tool_editor::merge(merge_base, running.bundle(), requested);
                draft = draft.with_files(&merged.files);
                // Until its conflicts are resolved it may not compile: it then
                // runs on the version's rules.
                if let Ok(next) = compiled(draft.next_version()).await {
                    backend.use_tool(next)?;
                }
                EditTarget::ChangeRequest {
                    tool_id,
                    tried,
                    conflicts: Mutex::new(merged.conflicts),
                }
            }
            None if tools.is_author(&running)? => EditTarget::Own(tool_id),
            None => EditTarget::SomeoneElses(tool_id),
        };
        Ok(self.start(target, draft, backend))
    }

    /// Starts editing a tool this device makes now: a blank one called
    /// `name`, with no data. Nothing of it leaves the editor until the
    /// person is done, which publishes its first version.
    pub async fn create(
        &self,
        tools: &ToolsRuntime,
        name: &str,
    ) -> Result<OpenedEditor, EditorsError> {
        let made = compiled(tools.add_genesis_by_this_device(blank(&tool_name(name)?))?).await?;
        let no_data = Database::open_in_memory().map_err(SimulatedBackendError::from)?;
        let backend = SimulatedBackend::new(tools.me()?, made.clone(), no_data)?;
        // A tool made from nothing begins with a name for the time being.
        let draft = Draft::of_a_new_tool(made).with_placeholder_name();
        Ok(self.start(EditTarget::New, draft, backend))
    }

    /// Calls the draft `name`, at once, also while a request runs: what the
    /// request calls it does not undo it. Gives the name as it was kept.
    pub async fn rename(&self, editor_id: &str, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        let session = self.session(editor_id)?;
        {
            let mut draft = locked(&session.draft);
            Arc::make_mut(&mut draft).rename(&name)?;
            if let Some(running_attempt) = locked(&session.running_attempt).as_ref() {
                *locked(&running_attempt.renamed) = Some(name.clone());
            }
        }
        // With conflicts still to resolve it may not compile: what is on show
        // then goes on as it was.
        match session.run_draft().await {
            Ok(()) | Err(EditorsError::Tools(ToolsRuntimeError::Tool(_))) => Ok(name),
            Err(error) => Err(error),
        }
    }

    /// One file of the editor's draft, as it is after the last finished
    /// change.
    pub fn draft_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let session = self.session(editor_id).ok()?;
        let draft = locked(&session.draft).clone();
        draft.files().ui_file(path).cloned()
    }

    /// One of the files of the page of the attempt that runs, as a check
    /// renders it.
    pub async fn rendered_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let running_attempt = self.session(editor_id).ok()?.running_attempt().ok()?;
        let attempt = running_attempt.attempt.lock().await;
        attempt.files().ui_file(path).cloned()
    }

    pub fn edited_tool(&self, editor_id: &str) -> Option<NetworkId> {
        self.session(editor_id).ok()?.target.tool_id()
    }

    /// A blob the draft stored in the editor's simulated backend.
    pub async fn draft_blob(
        &self,
        editor_id: &str,
        blob: &tool::BlobHash,
    ) -> Option<tool_node::ShownBlob> {
        let session = self.session(editor_id).ok()?;
        let (bytes, mime) = session.backend.lock().await.blob(blob)?;
        let mime = Some(mime);
        Some(tool_node::ShownBlob { bytes, mime })
    }

    /// Begins what is asked of the coding agent, on a copy of the draft's
    /// files, in place of anything asked before that did not finish.
    pub async fn begin_attempt(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
        asked: AgentRequest,
    ) -> Result<AttemptStart, EditorsError> {
        let session = self.session(editor_id)?;
        session.drop_attempt();
        let mut other_tools = Vec::new();
        for tool in tools.tools_other_than(session.tool_id()).await {
            let is_mine = tools.is_author(&tool)?;
            other_tools.push(OtherTool { tool, is_mine });
        }
        let draft = locked(&session.draft).clone();
        let resolved;
        let request = match (&asked, &session.target) {
            (AgentRequest::Change { request }, _) => Request::Change(request),
            (AgentRequest::Question { question }, _) => Request::Question(question),
            (AgentRequest::Description, EditTarget::ChangeRequest { tried, .. }) => {
                let RequestBundles {
                    merge_base,
                    requested,
                } = &tried.bundles;
                Request::Describe {
                    base: merge_base,
                    requested,
                }
            }
            (AgentRequest::Resolution, EditTarget::ChangeRequest { conflicts, .. }) => {
                resolved = std::mem::take(&mut *locked(conflicts));
                Request::Resolve(&resolved)
            }
            (AgentRequest::Description | AgentRequest::Resolution, _) => {
                return Err(not_trying_a_request());
            }
        };
        let (attempt, opening) = Attempt::begin(&draft, other_tools, request);
        let running_attempt = RunningAttempt {
            attempt: tokio::sync::Mutex::new(attempt),
            dropped: CancellationToken::new(),
            renamed: Mutex::default(),
            rendered: tokio::sync::Mutex::default(),
        };
        *locked(&session.running_attempt) = Some(Arc::new(running_attempt));
        Ok(AttemptStart {
            instructions: INSTRUCTIONS.to_string(),
            opening,
        })
    }

    /// Does `work` on the attempt that runs, unless it is dropped first.
    pub async fn work_on_attempt<T>(
        &self,
        editor_id: &str,
        work: impl AsyncFnOnce(&mut Attempt) -> Result<T, AttemptError>,
    ) -> Result<T, EditorsError> {
        let running_attempt = self.session(editor_id)?.running_attempt()?;
        let working = async {
            let mut attempt = running_attempt.attempt.lock().await;
            work(&mut attempt).await
        };
        tokio::select! {
            done = working => Ok(done?),
            () = running_attempt.dropped.cancelled() => Err(EditorsError::Stopped),
        }
    }

    /// Waits for something from outside for the attempt that runs, unless it is
    /// dropped first. The attempt is free meanwhile.
    pub async fn wait_for_attempt<T>(
        &self,
        editor_id: &str,
        coming: impl Future<Output = T>,
    ) -> Result<T, EditorsError> {
        let running_attempt = self.session(editor_id)?.running_attempt()?;
        tokio::select! {
            came = coming => Ok(came),
            () = running_attempt.dropped.cancelled() => Err(EditorsError::Stopped),
        }
    }

    /// The request finished: the attempt's files become the draft's, and
    /// the draft on show runs on them.
    pub async fn commit(&self, editor_id: &str) -> Result<CommitOutcome, EditorsError> {
        let session = self.session(editor_id)?;
        // The draft is held from before the attempt ends, so a rename
        // meanwhile is either the attempt's to keep or comes after it.
        let changed = {
            let mut draft = locked(&session.draft);
            let running_attempt = session.drop_attempt().ok_or(EditorsError::NoAttempt)?;
            let attempt = running_attempt.attempt.try_lock().map_err(|_| {
                EditorsError::Refused("the coding agent is still at work on it".to_string())
            })?;
            let draft = Arc::make_mut(&mut draft);
            let renamed = locked(&running_attempt.renamed).take();
            attempt.commit(draft, renamed.as_deref())?
        };
        if changed {
            // It passed the check as the tool's next version, so it compiles.
            session.run_draft().await?;
        }
        Ok(CommitOutcome { changed })
    }

    /// Drops the attempt that runs, if one does: nothing of it stays.
    pub fn drop_attempt(&self, editor_id: &str) {
        if let Ok(session) = self.session(editor_id) {
            session.drop_attempt();
        }
    }

    /// What the interface kept of the editor's conversation.
    pub fn conversation(&self, editor_id: &str) -> Result<Option<Value>, EditorsError> {
        Ok(locked(&self.session(editor_id)?.conversation).clone())
    }

    pub fn keep_conversation(
        &self,
        editor_id: &str,
        conversation: Option<Value>,
    ) -> Result<(), EditorsError> {
        *locked(&self.session(editor_id)?.conversation) = conversation;
        Ok(())
    }

    /// Turns down the change request the editor tries, and closes it.
    pub async fn decline_change_request(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let EditTarget::ChangeRequest { tool_id, tried, .. } = &session.target else {
            return Err(not_trying_a_request());
        };
        tools.decline_change_request(*tool_id, tried.hash).await?;
        self.discard(editor_id);
        Ok(())
    }

    /// Drops the editor's draft, its data and everything said.
    pub fn discard(&self, editor_id: &str) {
        let closed = locked(&self.sessions).remove(editor_id);
        if let Some(session) = closed {
            session.drop_attempt();
        }
    }

    // The person is done, and what comes of the draft is for whoever calls to
    // say: each of the next five closes the editor, and what was written in its
    // simulated backend goes nowhere. The other tools that change with the
    // draft go first: once the tool calls their functions, they have them. If
    // anything is refused the draft stays, to try again or discard.

    /// Creates the tool that began from nothing here, as this device's. Gives
    /// its id.
    pub async fn create_tool(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<NetworkId, EditorsError> {
        let session = self.session(editor_id)?;
        let EditTarget::New = &session.target else {
            return Err(not_of_a_new_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools, &session).await?;
        let tool_id = tools.create_tool(draft.next_version()).await?;
        self.discard(editor_id);
        Ok(tool_id)
    }

    /// Publishes the draft as the newest version of a tool of this device's.
    pub async fn publish_new_version(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let EditTarget::Own(tool_id) = &session.target else {
            return Err(not_of_ones_own_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools, &session).await?;
        let files = draft.files_on(&*tools.get(*tool_id).await?);
        tools.publish_new_version(*tool_id, files).await?;
        self.discard(editor_id);
        Ok(())
    }

    /// Asks the author of someone else's tool for the draft as its newest
    /// version.
    pub async fn create_change_request(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let EditTarget::SomeoneElses(tool_id) = &session.target else {
            return Err(not_of_someone_elses_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools, &session).await?;
        let files = draft.files_on(&*tools.get(*tool_id).await?);
        tools.create_change_request(*tool_id, files).await?;
        self.discard(editor_id);
        Ok(())
    }

    /// Accepts the change request the editor tries, as the draft has it,
    /// changed by the author or not.
    pub async fn accept_change_request(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let EditTarget::ChangeRequest { tool_id, tried, .. } = &session.target else {
            return Err(not_trying_a_request());
        };
        self.save_changed_tools(tools, &session).await?;
        let files = locked(&session.draft).files().clone();
        tools
            .accept_change_request(*tool_id, tried.hash, files)
            .await?;
        self.discard(editor_id);
        Ok(())
    }

    /// Saves only the other tools that change with a draft that is itself as
    /// it was. Gives those it saved.
    pub async fn save_other_tools(
        &self,
        tools: &ToolsRuntime,
        editor_id: &str,
    ) -> Result<Vec<ChangedToolInfo>, EditorsError> {
        let session = self.session(editor_id)?;
        if locked(&session.draft).is_changed() {
            return Err(EditorsError::Refused(
                "the draft changed too, and would be lost".to_string(),
            ));
        }
        let saved = self.save_changed_tools(tools, &session).await?;
        self.discard(editor_id);
        Ok(saved)
    }

    /// The draft, once the other tools that change with it are saved. Refused
    /// if it is as it was, also when changes undid each other.
    async fn changed_draft_to_hand_in(
        &self,
        tools: &ToolsRuntime,
        session: &Session,
    ) -> Result<Arc<Draft>, EditorsError> {
        if !locked(&session.draft).is_changed() {
            return Err(EditorsError::Refused("nothing changed".to_string()));
        }
        self.save_changed_tools(tools, session).await?;
        Ok(locked(&session.draft).clone())
    }

    /// Saves the other tools that change with the draft: one of the person's
    /// gets a new version, someone else's a change request. Each is then out
    /// of the draft, so that trying again after a failure does not save it
    /// twice. Gives those it saved.
    async fn save_changed_tools(
        &self,
        tools: &ToolsRuntime,
        session: &Session,
    ) -> Result<Vec<ChangedToolInfo>, EditorsError> {
        let changed_tools: Vec<ChangedTool> =
            locked(&session.draft).changed_tools().cloned().collect();
        let mut saved = Vec::new();
        for changed in changed_tools {
            let tool_id = changed.before().tool.network_id();
            let now = match tools.get(tool_id).await {
                Ok(tool) => tool,
                // Deleted since.
                Err(ToolsRuntimeError::UnknownTool(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            let merged = changed.merge_into(&now);
            if !merged.conflicts.is_empty() {
                return Err(EditorsError::ToolChangedSince(now.name().to_string()));
            }
            if changed.before().is_mine {
                tools.publish_new_version(tool_id, merged.files).await?;
            } else {
                tools.create_change_request(tool_id, merged.files).await?;
            }
            saved.push(ChangedToolInfo::of(&changed));
            Arc::make_mut(&mut locked(&session.draft)).remove_changed_tool(&tool_id);
        }
        Ok(saved)
    }

    /// Runs the code of `functions/<function_name>/` as the attempt has it, in
    /// the tool being edited or in `other_tool`, and gives its output. The
    /// coding model reads it, so it runs on what the tool's scenarios write.
    pub async fn try_function(
        &self,
        editor_id: &str,
        other_tool: Option<NetworkId>,
        function_name: &str,
        input: Value,
    ) -> Result<Value, EditorsError> {
        let running_attempt = self.session(editor_id)?.running_attempt()?;
        let next = running_attempt
            .attempt
            .lock()
            .await
            .next_version(other_tool)?;
        let tool = compiled(next).await?;
        let Some(function) = tool.functions().get(function_name).cloned() else {
            return Err(AttemptError::NoSuchFunction(function_name.to_string()).into());
        };
        let trying = run_blocking(move || {
            Ok(SimulatedBackend::with_scenario_data(tool)
                .and_then(|backend| backend.try_function(&function, &input)))
        });
        Ok(trying.await??)
    }

    /// What the draft gets for calling other tools, which are never the
    /// person's.
    pub async fn call_made_up_tool(
        &self,
        editor_id: &str,
        draft_backend: DraftBackend,
        call: &CallToOtherTools,
    ) -> Result<Value, EditorsError> {
        let session = self.session(editor_id)?;
        let answered = match draft_backend {
            DraftBackend::Shown => session.backend.lock().await.call_made_up_tool(call),
            DraftBackend::Rendered => {
                let running_attempt = session.running_attempt()?;
                let rendered = session.rendered(&running_attempt).await?;
                let (_, backend) = rendered.as_ref().expect("it was just made");
                backend.call_made_up_tool(call)
            }
        };
        answered.map_err(EditorsError::Refused)
    }

    /// Answers a call through the tool API, from the editor's simulated
    /// backend: the draft on show's, or the copy a render runs on.
    pub async fn answer(
        &self,
        editor_id: &str,
        draft_backend: DraftBackend,
        call: NodeCall,
    ) -> Result<AnswerWithEvents, EditorsError> {
        let session = self.session(editor_id)?;
        let answered = match draft_backend {
            DraftBackend::Shown => session.backend.lock().await.answer(call)?,
            DraftBackend::Rendered => {
                let running_attempt = session.running_attempt()?;
                let mut rendered = session.rendered(&running_attempt).await?;
                let (_, copy) = rendered.as_mut().expect("it was just made");
                copy.answer(call)?
            }
        };
        Ok(answered)
    }
}

#[cfg(test)]
mod tests;

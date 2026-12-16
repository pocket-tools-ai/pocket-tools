//! The tool editor on this device. Each open editor has its draft of the
//! tool's files, the coding agent's attempt at the request that runs, and
//! a stand-in backend the draft runs on: a copy of the tool's data, judged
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
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tool::{
    BundleHash, NetworkId, OpHash, Tool, ToolBundle,
    api::{Access, Member},
};
use tool_editor::{
    Attempt, AttemptError, Conflict, Draft, DraftError, INSTRUCTIONS, Request, StandIn,
    StandInError, blank,
};
use tool_store::Call;

use crate::{
    renders::{PageShown, RenderAsked, Renders},
    tools::{EditOutcome, RequestBundles, Tools, ToolsError, kept_name, off_the_runtime},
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
    Draft(#[from] DraftError),
    #[error(transparent)]
    Tools(#[from] ToolsError),
}

impl From<StandInError> for EditorsError {
    fn from(refusal: StandInError) -> Self {
        EditorsError::Refused(refusal.to_string())
    }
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
    /// What the draft calls the tool as the editor opens.
    pub name: String,
    pub mode: EditorMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ShownDraft {
    pub name: String,
    pub mode: EditorMode,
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
}

/// What became of a draft when the person was done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Finished {
    /// It began from nothing: it is a new tool of this device's.
    #[serde(rename_all = "camelCase")]
    Created { tool_id: NetworkId },
    /// The author's edit: it is the tool's newest version.
    Published,
    /// Anyone else's: it went to the author as a change request, and runs
    /// nowhere until the author accepts it.
    Requested,
    /// A change request the author tried: it is the tool's newest version.
    Accepted,
}

/// What the interface asks the coding agent.
#[derive(Clone, Debug, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Asked {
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
pub struct Begun {
    pub instructions: String,
    pub opening: String,
    /// The request alone, which it is told of it when it comes up again.
    pub in_short: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct Committed {
    /// Whether the draft is other than before.
    pub changed: bool,
}

/// A change request the author tries in the editor.
struct TriedRequest {
    hash: OpHash,
    bundles: RequestBundles,
}

/// The attempt at the request that runs, and what drops it: a tool still
/// at work on it then stops.
struct Attempting {
    attempt: tokio::sync::Mutex<Attempt>,
    dropped: CancellationToken,
    /// What the draft was called meanwhile, which outlasts what the attempt
    /// does to the manifest.
    renamed: Mutex<Option<String>>,
}

struct Session {
    /// The tool being edited; none for a tool made from nothing.
    tool_id: Option<NetworkId>,
    mode: EditorMode,
    /// What the tool is called while the draft's manifest can't be read.
    name_if_unreadable: String,
    /// The change request the draft is, when the author tries one.
    change_request: Option<TriedRequest>,
    conflicts: Mutex<Vec<Conflict>>,
    draft: Mutex<Arc<Draft>>,
    attempting: Mutex<Option<Arc<Attempting>>>,
    /// Kept with the draft for as long as it is, for the interface to show
    /// again: the interface's to say what it holds.
    conversation: Mutex<Option<Value>>,
    backend: tokio::sync::Mutex<StandIn>,
    /// A copy of the stand-in backend for the render a check asked for, on
    /// the files it renders, and the request it is for: what the draft on
    /// show runs on is the last finished change.
    rendered: tokio::sync::Mutex<Option<(u64, StandIn)>>,
}

impl Session {
    fn name(&self) -> String {
        let name = locked(&self.draft).name();
        if name.is_empty() {
            self.name_if_unreadable.clone()
        } else {
            name
        }
    }

    fn attempting(&self) -> Result<Arc<Attempting>, EditorsError> {
        locked(&self.attempting)
            .clone()
            .ok_or(EditorsError::NoAttempt)
    }

    /// Drops the attempt that runs, if one does.
    fn drop_attempt(&self) -> Option<Arc<Attempting>> {
        let dropped = locked(&self.attempting).take()?;
        dropped.dropped.cancel();
        Some(dropped)
    }
}

/// Which of an editor's stand-in backends answers the tool API: the one the
/// draft on show runs on, or the copy a check's render runs on.
#[derive(Clone, Copy, Debug)]
pub enum OfDraft {
    Shown,
    Rendered,
}

/// Every tool editor open on this device.
pub struct Editors {
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    renders: Arc<Renders>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("nothing panics while holding it")
}

fn new_editor_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn tool_name(asked: &str) -> Result<String, EditorsError> {
    kept_name(asked).ok_or_else(|| EditorsError::Refused("a tool needs a name".to_string()))
}

async fn compiled(files: ToolBundle) -> Result<Arc<Tool>, EditorsError> {
    let tool = off_the_runtime(move || Ok(files.compile()?)).await?;
    Ok(Arc::new(tool))
}

fn not_trying_a_request() -> EditorsError {
    EditorsError::Refused("this editor is not trying a change request".to_string())
}

impl Default for Editors {
    /// Without `rendering`, a check renders nothing, and says so.
    fn default() -> Self {
        let (renders, _) = Renders::new();
        Editors {
            sessions: Mutex::default(),
            renders,
        }
    }
}

impl Editors {
    /// With each draft a check asks to have rendered from now on, for
    /// whoever reaches the interface: it hands back what the interface
    /// found, or that it could not be asked, with `render_answered`.
    pub fn rendering(mut self) -> (Self, mpsc::UnboundedReceiver<RenderAsked>) {
        let (renders, asked) = Renders::new();
        self.renders = renders;
        (self, asked)
    }

    /// One file of what a check of the editor renders now.
    pub fn rendered_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        self.renders.file(editor_id, path)
    }

    /// What the interface found when it rendered a draft.
    pub fn render_answered(&self, request: u64, page: PageShown) {
        self.renders.answered(request, page);
    }

    fn session(&self, editor_id: &str) -> Result<Arc<Session>, EditorsError> {
        let session = locked(&self.sessions).get(editor_id).cloned();
        session.ok_or(EditorsError::NotEditing)
    }

    /// `running` is the tool as this device runs it; none for a tool made
    /// from nothing.
    fn start(
        &self,
        editor_id: String,
        running: Option<&Tool>,
        draft: Draft,
        backend: StandIn,
        change_request: Option<(TriedRequest, Vec<Conflict>)>,
        mode: EditorMode,
    ) -> OpenedEditor {
        let (change_request, conflicts) = change_request.unzip();
        let session = Session {
            tool_id: running.map(Tool::network_id),
            mode,
            // A request may leave the draft's manifest unreadable.
            name_if_unreadable: running
                .map(|running| running.manifest.name.clone())
                .unwrap_or_default(),
            change_request,
            conflicts: Mutex::new(conflicts.unwrap_or_default()),
            draft: Mutex::new(Arc::new(draft)),
            attempting: Mutex::default(),
            conversation: Mutex::default(),
            backend: tokio::sync::Mutex::new(backend),
            rendered: tokio::sync::Mutex::default(),
        };
        let name = session.name();
        locked(&self.sessions).insert(editor_id.clone(), Arc::new(session));
        OpenedEditor {
            editor_id,
            name,
            mode,
        }
    }

    pub fn draft(&self, editor_id: &str) -> Result<ShownDraft, EditorsError> {
        let session = self.session(editor_id)?;
        let draft = locked(&session.draft).clone();
        let conflicts = locked(&session.conflicts);
        Ok(ShownDraft {
            name: session.name(),
            mode: session.mode,
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            files: draft.files().hash(),
            conflicts: conflicts
                .iter()
                .map(|conflict| conflict.path.clone())
                .collect(),
        })
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data.
    pub async fn open(
        &self,
        tools: &Tools,
        tool_id: NetworkId,
    ) -> Result<OpenedEditor, EditorsError> {
        self.open_on(tools, tool_id, None).await
    }

    /// Starts trying a change request on the tool, as its author: the draft
    /// is the request brought onto the newest version, on a copy of the
    /// tool's data.
    pub async fn open_change_request(
        &self,
        tools: &Tools,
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
        tools: &Tools,
        tool_id: NetworkId,
        change_request: Option<TriedRequest>,
    ) -> Result<OpenedEditor, EditorsError> {
        let running = tools.get(tool_id).await?;
        let mode = if change_request.is_some() {
            EditorMode::TryingRequest
        } else if tools.is_author(&running)? {
            EditorMode::Editing
        } else {
            EditorMode::Suggesting
        };
        let me = tools.me()?;
        let data = tools.data(tool_id).await?;
        let mut backend = StandIn::on_a_copy(me, running.clone(), data.store)?;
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
        let change_request = match change_request {
            None => None,
            Some(tried) => {
                let RequestBundles { base, requested } = &tried.bundles;
                let merged = tool_editor::merge(base, running.bundle(), requested);
                draft = draft.with_files(&merged.files);
                // Until its conflicts are resolved it may not compile: it then
                // runs on the version's rules.
                let next = backend.next_version(draft.files().clone());
                if let Ok(next) = compiled(next).await {
                    backend.use_tool(next)?;
                }
                Some((tried, merged.conflicts))
            }
        };
        Ok(self.start(
            new_editor_id(),
            Some(&running),
            draft,
            backend,
            change_request,
            mode,
        ))
    }

    /// Starts editing a tool this device makes now: a blank one called
    /// `name`, with no data. Nothing of it leaves the editor until the
    /// person is done, which publishes its first version.
    pub async fn create(&self, tools: &Tools, name: &str) -> Result<OpenedEditor, EditorsError> {
        let made = compiled(tools.made_here(blank(&tool_name(name)?))?).await?;
        let backend = StandIn::of_a_new_tool(made.clone())?;
        // A tool made from nothing begins with a name for the time being.
        let draft = Draft::of_a_new_tool(made).with_placeholder_name();
        Ok(self.start(
            new_editor_id(),
            None,
            draft,
            backend,
            None,
            EditorMode::Creating,
        ))
    }

    /// Calls the draft `name`, at once, also while a request runs: what the
    /// request does to the manifest does not undo it. Gives the name as it
    /// was kept.
    pub fn rename(&self, editor_id: &str, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        let session = self.session(editor_id)?;
        let mut draft = locked(&session.draft);
        Arc::make_mut(&mut draft).rename(&name)?;
        if let Some(attempting) = locked(&session.attempting).as_ref() {
            *locked(&attempting.renamed) = Some(name.clone());
        }
        Ok(name)
    }

    /// One file of the editor's draft, as it is after the last finished
    /// change.
    pub fn draft_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let session = self.session(editor_id).ok()?;
        let draft = locked(&session.draft).clone();
        draft.files().files().get(path).cloned()
    }

    pub fn edited_tool(&self, editor_id: &str) -> Option<NetworkId> {
        self.session(editor_id).ok()?.tool_id
    }

    /// A blob the draft stored in the editor's stand-in backend.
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
    pub fn begin(&self, editor_id: &str, asked: Asked) -> Result<Begun, EditorsError> {
        let session = self.session(editor_id)?;
        session.drop_attempt();
        let draft = locked(&session.draft).clone();
        let renderer = self.renders.for_editor(editor_id);
        let tried = || {
            session
                .change_request
                .as_ref()
                .ok_or_else(not_trying_a_request)
        };
        let conflicts;
        let request = match &asked {
            Asked::Change { request } => Request::Change(request),
            Asked::Question { question } => Request::Question(question),
            Asked::Description => {
                let RequestBundles { base, requested } = &tried()?.bundles;
                Request::Describe { base, requested }
            }
            Asked::Resolution => {
                tried()?;
                conflicts = std::mem::take(&mut *locked(&session.conflicts));
                Request::Resolve(&conflicts)
            }
        };
        let (attempt, opening) = Attempt::begin(&draft, request, renderer);
        let attempting = Attempting {
            attempt: tokio::sync::Mutex::new(attempt),
            dropped: CancellationToken::new(),
            renamed: Mutex::default(),
        };
        *locked(&session.attempting) = Some(Arc::new(attempting));
        Ok(Begun {
            instructions: INSTRUCTIONS.to_string(),
            opening: opening.whole,
            in_short: opening.in_short,
        })
    }

    /// Does `work` on the attempt that runs, unless it is dropped first.
    pub async fn attempt<T>(
        &self,
        editor_id: &str,
        work: impl AsyncFnOnce(&mut Attempt) -> Result<T, AttemptError>,
    ) -> Result<T, EditorsError> {
        let attempting = self.session(editor_id)?.attempting()?;
        let working = async {
            let mut attempt = attempting.attempt.lock().await;
            work(&mut attempt).await
        };
        tokio::select! {
            done = working => Ok(done?),
            () = attempting.dropped.cancelled() => Err(EditorsError::Stopped),
        }
    }

    /// What to tell the coding model when what its attempt changed does not
    /// pass the check; nothing if it passes, or nothing changed.
    pub async fn failing_check(&self, editor_id: &str) -> Result<Option<String>, EditorsError> {
        self.attempt(editor_id, async |attempt| Ok(attempt.failing_check().await))
            .await
    }

    /// The request finished: the attempt's files become the draft's, and
    /// the draft on show runs on them.
    pub async fn commit(&self, editor_id: &str) -> Result<Committed, EditorsError> {
        let session = self.session(editor_id)?;
        // The draft is held from before the attempt ends, so a rename
        // meanwhile is either the attempt's to keep or comes after it.
        let changed = {
            let mut draft = locked(&session.draft);
            let attempting = session.drop_attempt().ok_or(EditorsError::NoAttempt)?;
            let attempt = attempting.attempt.try_lock().map_err(|_| {
                EditorsError::Refused("the coding agent is still at work on it".to_string())
            })?;
            let draft = Arc::make_mut(&mut draft);
            let changed = attempt.commit(draft);
            if let Some(name) = locked(&attempting.renamed).take() {
                draft.rename(&name)?;
            }
            changed.then(|| draft.files().clone())
        };
        if let Some(files) = &changed {
            let mut backend = session.backend.lock().await;
            // It passed the check as the tool's next version, so it compiles.
            let next = compiled(backend.next_version(files.clone())).await?;
            backend.use_tool(next)?;
        }
        Ok(Committed {
            changed: changed.is_some(),
        })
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
    pub async fn decline(&self, tools: &Tools, editor_id: &str) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let (Some(tool_id), Some(tried)) = (session.tool_id, &session.change_request) else {
            return Err(not_trying_a_request());
        };
        tools.decline_change_request(tool_id, tried.hash).await?;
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

    /// The person is done. The draft of a tool becomes one edit of it: the
    /// author's a new version, anyone else's a change request. A change
    /// request the author tried is accepted, as the draft has it. The draft
    /// of a tool that began from nothing becomes a tool of this device's.
    /// Gives nothing if no change was made. What was written in the
    /// editor's stand-in backend goes nowhere. If the draft is refused it
    /// stays, to try again or discard.
    pub async fn finish(
        &self,
        tools: &Tools,
        editor_id: &str,
    ) -> Result<Option<Finished>, EditorsError> {
        let session = self.session(editor_id)?;
        let draft = locked(&session.draft).clone();
        if let (Some(tool_id), Some(tried)) = (session.tool_id, &session.change_request) {
            let files = draft.files().clone();
            tools
                .accept_change_request(tool_id, tried.hash, files)
                .await?;
            self.discard(editor_id);
            return Ok(Some(Finished::Accepted));
        }
        // Nothing to hand in, also when changes undid each other.
        if !draft.is_changed() {
            self.discard(editor_id);
            return Ok(None);
        }
        let finished = match session.tool_id {
            Some(tool_id) => match tools.edit(tool_id, draft.files().clone()).await? {
                EditOutcome::Published { .. } => Finished::Published,
                EditOutcome::Requested { .. } => Finished::Requested,
            },
            None => Finished::Created {
                tool_id: tools.install_made_here(draft.next_version()).await?,
            },
        };
        self.discard(editor_id);
        Ok(Some(finished))
    }

    /// Answers a call through the tool API, from the editor's stand-in
    /// backend: the draft on show's, or the copy a render runs on.
    pub async fn answer(
        &self,
        editor_id: &str,
        stand_in: OfDraft,
        call: Call,
    ) -> Result<Value, EditorsError> {
        let session = self.session(editor_id)?;
        let answer = match stand_in {
            OfDraft::Shown => session.backend.lock().await.answer(call),
            OfDraft::Rendered => {
                let mut rendered = self.rendered(&session, editor_id).await?;
                let (_, backend) = rendered.as_mut().expect("it was just made");
                backend.answer(call)
            }
        };
        Ok(answer?)
    }

    /// The copy of the stand-in backend that the render going on runs on,
    /// made on the first call of each render: a copy of what was written in
    /// the editor, on the rules of the files rendered.
    async fn rendered<'a>(
        &self,
        session: &'a Session,
        editor_id: &str,
    ) -> Result<tokio::sync::MutexGuard<'a, Option<(u64, StandIn)>>, EditorsError> {
        let Some((request, files)) = self.renders.being_rendered(editor_id) else {
            return Err(EditorsError::Refused(
                "nothing of this editor is being rendered".to_string(),
            ));
        };
        let mut rendered = session.rendered.lock().await;
        if rendered.as_ref().map(|(made_for, _)| *made_for) != Some(request) {
            let mut copy = session.backend.lock().await.copy()?;
            let next = compiled(copy.next_version((*files).clone())).await?;
            copy.use_tool(next)?;
            *rendered = Some((request, copy));
        }
        Ok(rendered)
    }
}

#[cfg(test)]
mod tests;

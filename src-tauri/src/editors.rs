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
use tokio_util::sync::CancellationToken;
use tool::{
    BundleHash, NetworkId, OpHash, Problem, Tool, ToolBundle,
    api::{Access, Member},
};
use tool_editor::{
    Answered, Attempt, AttemptError, Conflict, Draft, INSTRUCTIONS, OtherTool, OtherTools, Request,
    StandIn, StandInError, blank,
};
use tool_store::{Call, Database};

use crate::tools::{
    Caller, EditOutcome, Person, RequestBundles, Tools, ToolsError, off_the_runtime,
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
    StandIn(#[from] StandInError),
    #[error(transparent)]
    Tools(#[from] ToolsError),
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
    /// The person's other tools that change with this one, to connect them.
    pub other_tools: Vec<ChangedTool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangedTool {
    pub name: String,
    /// Someone else's gets a change request.
    pub is_mine: bool,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct Committed {
    /// Whether the draft is other than before.
    pub changed: bool,
}

struct TriedRequest {
    hash: OpHash,
    bundles: RequestBundles,
}

/// What an editor edits, which decides what being done makes of the draft.
enum Edits {
    New,
    Own(NetworkId),
    Someone(NetworkId),
    Request {
        tool_id: NetworkId,
        tried: TriedRequest,
        conflicts: Mutex<Vec<Conflict>>,
    },
}

impl Edits {
    fn mode(&self) -> EditorMode {
        match self {
            Edits::New => EditorMode::Creating,
            Edits::Own(_) => EditorMode::Editing,
            Edits::Someone(_) => EditorMode::Suggesting,
            Edits::Request { .. } => EditorMode::TryingRequest,
        }
    }

    fn tool_id(&self) -> Option<NetworkId> {
        match self {
            Edits::New => None,
            Edits::Own(tool_id) | Edits::Someone(tool_id) | Edits::Request { tool_id, .. } => {
                Some(*tool_id)
            }
        }
    }
}

/// The copy of the stand-in backend a render of an attempt runs on, and the
/// files it was made for.
type Rendered = Option<(BundleHash, StandIn)>;

/// The attempt at the request that runs, and what drops it: a tool still
/// at work on it then stops.
struct Attempting {
    attempt: tokio::sync::Mutex<Attempt>,
    dropped: CancellationToken,
    /// What the draft was called meanwhile, which outlasts what the attempt
    /// calls it.
    renamed: Mutex<Option<String>>,
    rendered: tokio::sync::Mutex<Rendered>,
}

struct Session {
    edits: Edits,
    draft: Mutex<Arc<Draft>>,
    attempting: Mutex<Option<Arc<Attempting>>>,
    /// Kept with the draft for as long as it is, for the interface to show
    /// again: the interface's to say what it holds.
    conversation: Mutex<Option<Value>>,
    backend: tokio::sync::Mutex<StandIn>,
}

impl Session {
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

    /// The copy of the stand-in backend that a render of the attempt's files
    /// runs on: a copy of what was written in the editor, on the rules of
    /// those files, made again whenever they change.
    async fn rendered<'a>(
        &self,
        attempting: &'a Attempting,
    ) -> Result<tokio::sync::MutexGuard<'a, Rendered>, EditorsError> {
        let files = attempting.attempt.lock().await.files().clone();
        let hash = files.hash();
        let mut rendered = attempting.rendered.lock().await;
        if rendered.as_ref().map(|(made_for, _)| *made_for) != Some(hash) {
            let mut copy = self.backend.lock().await.copy()?;
            let next = locked(&self.draft).next_version_of(files);
            copy.use_tool(compiled(next).await?)?;
            *rendered = Some((hash, copy));
        }
        Ok(rendered)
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
    let tool = off_the_runtime(move || Ok(files.compile()?)).await?;
    Ok(Arc::new(tool))
}

/// The person's tools but the one that is edited. One whose files no
/// longer make a tool has nothing to connect to.
async fn other_tools(tools: &Tools, edited: NetworkId) -> Result<Vec<OtherTool>, EditorsError> {
    let mut others = Vec::new();
    for record in tools.recorded() {
        if record.network_id == edited {
            continue;
        }
        if let Ok(tool) = tools.get(record.network_id).await {
            let is_mine = tools.is_author(&tool)?;
            others.push(OtherTool::new(tool, is_mine));
        }
    }
    Ok(others)
}

fn compiled_drafts(others: &OtherTools) -> HashMap<NetworkId, Arc<Tool>> {
    others
        .changed()
        .filter_map(|(tool_id, other)| Some((tool_id, other.compiled()?)))
        .collect()
}

fn not_trying_a_request() -> EditorsError {
    EditorsError::Refused("this editor is not trying a change request".to_string())
}

impl Editors {
    fn session(&self, editor_id: &str) -> Result<Arc<Session>, EditorsError> {
        let session = locked(&self.sessions).get(editor_id).cloned();
        session.ok_or(EditorsError::NotEditing)
    }

    fn start(&self, edits: Edits, draft: Draft, backend: StandIn) -> OpenedEditor {
        let editor_id = uuid::Uuid::new_v4().to_string();
        let mode = edits.mode();
        let session = Session {
            edits,
            draft: Mutex::new(Arc::new(draft)),
            attempting: Mutex::default(),
            conversation: Mutex::default(),
            backend: tokio::sync::Mutex::new(backend),
        };
        locked(&self.sessions).insert(editor_id.clone(), Arc::new(session));
        OpenedEditor { editor_id, mode }
    }

    pub fn draft(&self, editor_id: &str) -> Result<ShownDraft, EditorsError> {
        let session = self.session(editor_id)?;
        let draft = locked(&session.draft).clone();
        let conflicts = match &session.edits {
            Edits::Request { conflicts, .. } => locked(conflicts)
                .iter()
                .map(|conflict| conflict.path.clone())
                .collect(),
            _ => Vec::new(),
        };
        let other_tools: Vec<_> = draft
            .others()
            .changed()
            .map(|(_, other)| ChangedTool {
                name: other.running().name().to_string(),
                is_mine: other.is_mine,
            })
            .collect();
        Ok(ShownDraft {
            name: draft.name(),
            changed: draft.is_changed() || !other_tools.is_empty(),
            blank: draft.is_blank(),
            files: draft.files().hash(),
            conflicts,
            other_tools,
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
        let me = tools.me()?;
        let data = tools.data(tool_id).await?;
        let mut backend = StandIn::new(me, running.clone(), data.store)?;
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
        let edits = match change_request {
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
                Edits::Request {
                    tool_id,
                    tried,
                    conflicts: Mutex::new(merged.conflicts),
                }
            }
            None if tools.is_author(&running)? => Edits::Own(tool_id),
            None => Edits::Someone(tool_id),
        };
        Ok(self.start(edits, draft, backend))
    }

    /// Starts editing a tool this device makes now: a blank one called
    /// `name`, with no data. Nothing of it leaves the editor until the
    /// person is done, which publishes its first version.
    pub async fn create(&self, tools: &Tools, name: &str) -> Result<OpenedEditor, EditorsError> {
        let made = compiled(tools.made_here(blank(&tool_name(name)?))?).await?;
        let no_data = Database::open_in_memory().map_err(StandInError::from)?;
        let backend = StandIn::new(tools.me()?, made.clone(), no_data)?;
        // A tool made from nothing begins with a name for the time being.
        let draft = Draft::of_a_new_tool(made).with_placeholder_name();
        Ok(self.start(Edits::New, draft, backend))
    }

    /// Calls the draft `name`, at once, also while a request runs: what the
    /// request calls it does not undo it. Gives the name as it was kept.
    pub async fn rename(&self, editor_id: &str, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        let session = self.session(editor_id)?;
        {
            let mut draft = locked(&session.draft);
            Arc::make_mut(&mut draft).rename(&name)?;
            if let Some(attempting) = locked(&session.attempting).as_ref() {
                *locked(&attempting.renamed) = Some(name.clone());
            }
        }
        // With conflicts still to resolve it may not compile: what is on show
        // then goes on as it was.
        match session.run_draft().await {
            Ok(()) | Err(EditorsError::Tools(ToolsError::Tool(_))) => Ok(name),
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
        let attempting = self.session(editor_id).ok()?.attempting().ok()?;
        let attempt = attempting.attempt.lock().await;
        attempt.files().ui_file(path).cloned()
    }

    pub fn edited_tool(&self, editor_id: &str) -> Option<NetworkId> {
        self.session(editor_id).ok()?.edits.tool_id()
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
    pub async fn begin(
        &self,
        tools: &Tools,
        editor_id: &str,
        asked: Asked,
    ) -> Result<Begun, EditorsError> {
        let session = self.session(editor_id)?;
        session.drop_attempt();
        let others = other_tools(tools, session.tool_id()).await?;
        let draft = Draft::clone(&locked(&session.draft)).with_others(others);
        let resolved;
        let request = match (&asked, &session.edits) {
            (Asked::Change { request }, _) => Request::Change(request),
            (Asked::Question { question }, _) => Request::Question(question),
            (Asked::Description, Edits::Request { tried, .. }) => {
                let RequestBundles {
                    merge_base,
                    requested,
                } = &tried.bundles;
                Request::Describe {
                    base: merge_base,
                    requested,
                }
            }
            (Asked::Resolution, Edits::Request { conflicts, .. }) => {
                resolved = std::mem::take(&mut *locked(conflicts));
                Request::Resolve(&resolved)
            }
            (Asked::Description | Asked::Resolution, _) => return Err(not_trying_a_request()),
        };
        let (attempt, opening) = Attempt::begin(&draft, request);
        let attempting = Attempting {
            attempt: tokio::sync::Mutex::new(attempt),
            dropped: CancellationToken::new(),
            renamed: Mutex::default(),
            rendered: tokio::sync::Mutex::default(),
        };
        *locked(&session.attempting) = Some(Arc::new(attempting));
        Ok(Begun {
            instructions: INSTRUCTIONS.to_string(),
            opening,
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
            let renamed = locked(&attempting.renamed).take();
            attempt.commit(draft, renamed.as_deref())?
        };
        if changed {
            // It passed the check as the tool's next version, so it compiles.
            session.run_draft().await?;
        }
        Ok(Committed { changed })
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
        let Edits::Request { tool_id, tried, .. } = &session.edits else {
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
        // Those that answer go first: once the tool asks, they can.
        let others = self.hand_in_others(tools, &session).await?;
        let draft = locked(&session.draft).clone();
        let finished = match &session.edits {
            Edits::Request { tool_id, tried, .. } => {
                let files = draft.files().clone();
                tools
                    .accept_change_request(*tool_id, tried.hash, files)
                    .await?;
                Some(Finished::Accepted)
            }
            // Nothing to hand in, also when changes undid each other.
            _ if !draft.is_changed() => others,
            Edits::New => Some(Finished::Created {
                tool_id: tools.install_made_here(draft.next_version()).await?,
            }),
            Edits::Own(tool_id) | Edits::Someone(tool_id) => {
                Some(match tools.edit(*tool_id, draft.files().clone()).await? {
                    EditOutcome::Published => Finished::Published,
                    EditOutcome::Requested => Finished::Requested,
                })
            }
        };
        self.discard(editor_id);
        Ok(finished)
    }

    /// Hands in what was changed in the person's other tools: a new version
    /// of theirs, a change request for someone else's. One handed in is done
    /// with, if what comes after fails and all of it is tried again.
    async fn hand_in_others(
        &self,
        tools: &Tools,
        session: &Session,
    ) -> Result<Option<Finished>, EditorsError> {
        let changed: Vec<_> = locked(&session.draft)
            .others()
            .changed()
            .map(|(tool_id, other)| (tool_id, other.clone()))
            .collect();
        let mut finished = None;
        for (tool_id, other) in changed {
            let running = match tools.get(tool_id).await {
                Ok(running) => running,
                // Deleted since: there is nothing to connect to.
                Err(ToolsError::UnknownTool(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            let merged =
                tool_editor::merge(other.running().bundle(), running.bundle(), &other.files());
            if !merged.conflicts.is_empty() {
                return Err(EditorsError::Refused(format!(
                    "{} has changed since: ask for the connection again",
                    running.name()
                )));
            }
            let outcome = match tools.edit(tool_id, merged.files).await? {
                EditOutcome::Published => Finished::Published,
                EditOutcome::Requested => Finished::Requested,
            };
            Arc::make_mut(&mut locked(&session.draft)).handed_in(&tool_id);
            finished.get_or_insert(outcome);
        }
        Ok(finished)
    }

    /// Runs the code of `mcp/<name>/` as the attempt has it, in the tool
    /// that is edited or in `other`, on the tool's data. What it writes goes
    /// nowhere. Says what came of it, for the model: the output, but for
    /// another tool's, which nobody granted it.
    pub async fn try_definition(
        &self,
        tools: &Tools,
        editor_id: &str,
        other: Option<NetworkId>,
        name: &str,
        input: &Value,
    ) -> Result<String, EditorsError> {
        let session = self.session(editor_id)?;
        let attempting = session.attempting()?;
        let next = attempting.attempt.lock().await.next_version(other)?;
        let tool = compiled(next).await?;
        let Some(definition) = tool.exposed().get(name) else {
            return Err(AttemptError::NoSuchDefinition(name.to_string()).into());
        };
        if other.is_none() {
            let rendered = session.rendered(&attempting).await?;
            let (_, copy) = rendered.as_ref().expect("it was just made");
            return Ok(copy.try_definition(definition, input)?.to_string());
        }
        tools.try_definition(&tool, definition, input).await?;
        Ok("It works, and what it answers fits the output schema. It is another tool's data, so it is not shown here.".to_string())
    }

    /// The draft as it calls the person's other tools, in the version on
    /// show or in the one a render runs on.
    pub async fn caller(
        &self,
        tools: &Tools,
        editor_id: &str,
        stand_in: OfDraft,
        person: Option<Arc<dyn Person>>,
    ) -> Result<Caller, EditorsError> {
        let session = self.session(editor_id)?;
        let (tool, drafts) = match stand_in {
            OfDraft::Shown => {
                let tool = session.backend.lock().await.tool().clone();
                (tool, compiled_drafts(locked(&session.draft).others()))
            }
            OfDraft::Rendered => {
                let attempting = session.attempting()?;
                let tool = {
                    let rendered = session.rendered(&attempting).await?;
                    let (_, copy) = rendered.as_ref().expect("it was just made");
                    copy.tool().clone()
                };
                let drafts = compiled_drafts(attempting.attempt.lock().await.others());
                (tool, drafts)
            }
        };
        Ok(Caller::draft_page(tools, tool, person, drafts))
    }

    /// Answers a call through the tool API, from the editor's stand-in
    /// backend: the draft on show's, or the copy a render runs on.
    pub async fn answer(
        &self,
        editor_id: &str,
        stand_in: OfDraft,
        call: Call,
    ) -> Result<Answered, EditorsError> {
        let session = self.session(editor_id)?;
        let answered = match stand_in {
            OfDraft::Shown => session.backend.lock().await.answer(call)?,
            OfDraft::Rendered => {
                let attempting = session.attempting()?;
                let mut rendered = session.rendered(&attempting).await?;
                let (_, copy) = rendered.as_mut().expect("it was just made");
                copy.answer(call)?
            }
        };
        Ok(answered)
    }
}

#[cfg(test)]
mod tests;

//! The tool editor on this device. Each open editor has its draft of the
//! tool's files, the coding agent's attempt at the request that runs, and
//! a stand-in backend the draft runs on: a copy of the tool's data, judged
//! by the draft's rules, that nothing leaves. The interface runs the coding
//! agent's loop and has the attempt do what the model asks for; the
//! attempt's files become the draft's once the request finishes, and an
//! attempt dropped leaves nothing. When the person is done the draft
//! becomes an edit of the tool, or the person's own of it, or, if the editor
//! began from nothing, a new tool of this device's.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tool::{
    BundleHash, NetworkId, OpHash, Tool, ToolBundle,
    api::{Access, Member},
};
use tool_editor::{
    Answered, Attempt, AttemptError, Conflict, Draft, INSTRUCTIONS, Request, StandIn, StandInError,
    blank,
};
use tool_store::{Call, Database};

use crate::tools::{EditOutcome, RequestBundles, ToCombine, Tools, ToolsError, off_the_runtime};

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
    /// Someone else's tool: what is done here is the person's own, or is
    /// suggested to its author.
    Suggesting,
    /// What the person made theirs of someone else's tool, being brought
    /// onto its author's version since.
    Combining,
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
    /// It has other rules than the tool, or another name, which are
    /// everyone's: it can't be the person's own.
    pub is_for_everyone: bool,
    /// The files a change request being tried, or the person's own, and the
    /// newest version both changed, still for the coding agent to bring over.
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
    /// It is the person's own of someone's tool, on this device alone.
    Kept,
}

/// How far an edit of someone else's tool is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Reach {
    /// It is this person's own.
    Me,
    /// It is suggested to the tool's author, for everyone who has it.
    Everyone,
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
    /// What the person made theirs of the tool, brought onto its author's
    /// version since.
    Combination,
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
    Someone {
        tool_id: NetworkId,
        /// The author's version the draft was made from.
        based_on: BundleHash,
    },
    Combine {
        tool_id: NetworkId,
        combined: Box<ToCombine>,
        /// The coding agent finished bringing them together.
        done: AtomicBool,
    },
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
            Edits::Someone { .. } => EditorMode::Suggesting,
            Edits::Combine { .. } => EditorMode::Combining,
            Edits::Request { .. } => EditorMode::TryingRequest,
        }
    }

    fn tool_id(&self) -> Option<NetworkId> {
        match self {
            Edits::New => None,
            Edits::Own(tool_id)
            | Edits::Someone { tool_id, .. }
            | Edits::Combine { tool_id, .. }
            | Edits::Request { tool_id, .. } => Some(*tool_id),
        }
    }
}

/// The copy of the stand-in backend a render of an attempt runs on, and the
/// files and the name it was made for.
type Rendered = Option<(BundleHash, String, StandIn)>;

/// The attempt at the request that runs, and what drops it: a tool still
/// at work on it then stops.
struct Attempting {
    asked: Asked,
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
    /// The changes the person asked for that are in the draft, in their
    /// words.
    asked: Mutex<Vec<String>>,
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

    /// The copy of the stand-in backend that a render of the attempt's files
    /// runs on: a copy of what was written in the editor, on the rules of
    /// those files, made again whenever they change.
    async fn rendered<'a>(
        &self,
        attempting: &'a Attempting,
    ) -> Result<tokio::sync::MutexGuard<'a, Rendered>, EditorsError> {
        let (files, name) = {
            let attempt = attempting.attempt.lock().await;
            (attempt.files().clone(), attempt.name().map(str::to_string))
        };
        let name = name.unwrap_or_else(|| locked(&self.draft).name().to_string());
        let hash = files.hash();
        let mut rendered = attempting.rendered.lock().await;
        let made_for = rendered.as_ref().map(|(files, name, _)| (files, name));
        if made_for != Some((&hash, &name)) {
            let mut copy = self.backend.lock().await.copy()?;
            let next = locked(&self.draft).next_version_of(files);
            copy.use_tool(compiled(next).await?)?;
            copy.call_it(&name);
            *rendered = Some((hash, name, copy));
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
            asked: Mutex::default(),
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
            Edits::Combine { combined, done, .. } if !done.load(Ordering::SeqCst) => {
                let conflicts = combined.merged.conflicts.iter();
                conflicts.map(|conflict| conflict.path.clone()).collect()
            }
            _ => Vec::new(),
        };
        Ok(ShownDraft {
            name: draft.name().to_string(),
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            files: draft.files().hash(),
            is_for_everyone: draft.is_for_everyone(),
            conflicts,
        })
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data. Where what is the person's own waits to be
    /// brought onto its author's version, the draft is what could be brought
    /// over by itself.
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
        let name = tools.name(tool_id)?;
        let based_on = tools.official(tool_id)?;
        let running = tools.get(tool_id).await?;
        let me = tools.me()?;
        let data = tools.data(tool_id).await?;
        let mut backend = StandIn::new(me, running.clone(), &name, data.store)?;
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
        let mut draft = Draft::of(running.clone(), &name);
        let edits = match change_request {
            Some(tried) => {
                let RequestBundles {
                    base,
                    requested,
                    base_name,
                    requested_name,
                } = &tried.bundles;
                let merged = tool_editor::merge(base, running.bundle(), requested);
                // Called as they ask, unless the author has called it
                // something else since.
                let renamed = requested_name != base_name && *base_name == name;
                let name = if renamed { requested_name } else { &name };
                draft = draft.with(name, &merged.files);
                backend.call_it(name);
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
            None => match tools.to_combine(tool_id).await? {
                Some(combined) => {
                    draft = Draft::of(combined.official.clone(), &name)
                        .with(&name, &combined.merged.files);
                    if let Ok(next) = compiled(draft.next_version()).await {
                        backend.use_tool(next)?;
                    }
                    Edits::Combine {
                        tool_id,
                        combined: Box::new(combined),
                        done: AtomicBool::new(false),
                    }
                }
                None => Edits::Someone { tool_id, based_on },
            },
        };
        Ok(self.start(edits, draft, backend))
    }

    /// Starts editing a tool this device makes now: a blank one called
    /// `name`, with no data. Nothing of it leaves the editor until the
    /// person is done, which publishes its first version.
    pub async fn create(&self, tools: &Tools, name: &str) -> Result<OpenedEditor, EditorsError> {
        let name = tool_name(name)?;
        let made = compiled(tools.made_here(blank(&name))?).await?;
        let no_data = Database::open_in_memory().map_err(StandInError::from)?;
        let backend = StandIn::new(tools.me()?, made.clone(), &name, no_data)?;
        // A tool made from nothing begins with a name for the time being.
        let draft = Draft::of_a_new_tool(made, &name).with_placeholder_name();
        Ok(self.start(Edits::New, draft, backend))
    }

    /// Calls the draft `name`, at once, also while a request runs: what the
    /// request calls it does not undo it. Gives the name as it
    /// was kept.
    pub async fn rename(&self, editor_id: &str, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        let session = self.session(editor_id)?;
        {
            let mut draft = locked(&session.draft);
            Arc::make_mut(&mut draft).rename(&name);
            if let Some(attempting) = locked(&session.attempting).as_ref() {
                *locked(&attempting.renamed) = Some(name.clone());
            }
        }
        session.backend.lock().await.call_it(&name);
        Ok(name)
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
    pub fn begin(&self, editor_id: &str, asked: Asked) -> Result<Begun, EditorsError> {
        let session = self.session(editor_id)?;
        session.drop_attempt();
        let draft = locked(&session.draft).clone();
        let resolved;
        let request = match (&asked, &session.edits) {
            (Asked::Change { request }, _) => Request::Change(request),
            (Asked::Question { question }, _) => Request::Question(question),
            (Asked::Description, Edits::Request { tried, .. }) => {
                let asks = &tried.bundles;
                let renamed = (asks.base_name.as_str(), asks.requested_name.as_str());
                Request::Describe {
                    base: &asks.base,
                    requested: &asks.requested,
                    renamed: Some(renamed).filter(|(was, asks)| was != asks),
                }
            }
            (Asked::Resolution, Edits::Request { conflicts, .. }) => {
                resolved = std::mem::take(&mut *locked(conflicts));
                Request::Resolve(&resolved)
            }
            (Asked::Combination, Edits::Combine { combined, .. }) => Request::Combine {
                asked: &combined.asked,
                base: &combined.base,
                newest: combined.official.bundle(),
                conflicts: &combined.merged.conflicts,
            },
            (Asked::Description | Asked::Resolution, _) => return Err(not_trying_a_request()),
            (Asked::Combination, _) => {
                return Err(EditorsError::Refused(
                    "nothing waits to be brought together in this editor".to_string(),
                ));
            }
        };
        let (attempt, opening) = Attempt::begin(&draft, request);
        let attempting = Attempting {
            asked,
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
        let next = {
            let mut draft = locked(&session.draft);
            let attempting = session.drop_attempt().ok_or(EditorsError::NoAttempt)?;
            let attempt = attempting.attempt.try_lock().map_err(|_| {
                EditorsError::Refused("the coding agent is still at work on it".to_string())
            })?;
            let draft = Arc::make_mut(&mut draft);
            let changed = attempt.commit(draft);
            if let Some(name) = locked(&attempting.renamed).take() {
                draft.rename(&name);
            }
            match (&attempting.asked, &session.edits) {
                (Asked::Change { request }, _) if changed => {
                    locked(&session.asked).push(request.clone());
                }
                (Asked::Combination, Edits::Combine { done, .. }) => {
                    done.store(true, Ordering::SeqCst);
                }
                _ => {}
            }
            changed.then(|| draft.next_version())
        };
        let changed = next.is_some();
        if let Some(next) = next {
            // It passed the check as the tool's next version, so it compiles.
            let next = compiled(next).await?;
            let name = locked(&session.draft).name().to_string();
            let mut backend = session.backend.lock().await;
            backend.use_tool(next)?;
            backend.call_it(&name);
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
    /// author's a new version, anyone else's their own or a change request,
    /// as `reach` says, which is theirs alone to choose. A change
    /// request the author tried is accepted, as the draft has it. The draft
    /// of a tool that began from nothing becomes a tool of this device's.
    /// Gives nothing if no change was made. What was written in the
    /// editor's stand-in backend goes nowhere. If the draft is refused it
    /// stays, to try again or discard.
    pub async fn finish(
        &self,
        tools: &Tools,
        editor_id: &str,
        reach: Reach,
    ) -> Result<Option<Finished>, EditorsError> {
        let session = self.session(editor_id)?;
        let draft = locked(&session.draft).clone();
        let name = draft.name().to_string();
        let finished = match &session.edits {
            Edits::Request { tool_id, tried, .. } => {
                let files = draft.files().clone();
                tools
                    .accept_change_request(*tool_id, tried.hash, name, files)
                    .await?;
                Some(Finished::Accepted)
            }
            Edits::Combine {
                tool_id,
                combined,
                done,
            } if reach == Reach::Me => {
                if !done.load(Ordering::SeqCst) {
                    return Err(EditorsError::Refused(
                        "your changes and the author's are not together yet".to_string(),
                    ));
                }
                let based_on = combined.official.bundle().hash();
                self.keep(tools, &session, *tool_id, based_on).await?
            }
            // Nothing to hand in, also when changes undid each other.
            _ if !draft.is_changed() => None,
            Edits::New => Some(Finished::Created {
                tool_id: tools.install_made_here(name, draft.next_version()).await?,
            }),
            Edits::Someone { tool_id, based_on } if reach == Reach::Me => {
                self.keep(tools, &session, *tool_id, *based_on).await?
            }
            Edits::Own(tool_id)
            | Edits::Someone { tool_id, .. }
            | Edits::Combine { tool_id, .. } => Some(
                match tools.edit(*tool_id, name, draft.files().clone()).await? {
                    EditOutcome::Published => Finished::Published,
                    EditOutcome::Requested => Finished::Requested,
                },
            ),
        };
        self.discard(editor_id);
        Ok(finished)
    }

    async fn keep(
        &self,
        tools: &Tools,
        session: &Session,
        tool_id: NetworkId,
        based_on: BundleHash,
    ) -> Result<Option<Finished>, EditorsError> {
        let draft = locked(&session.draft).clone();
        if draft.is_for_everyone() {
            return Err(EditorsError::Refused(
                "the rules and the name are the same for everyone: a change of them can only be suggested to the tool's author"
                    .to_string(),
            ));
        }
        let asked = locked(&session.asked).clone();
        let files = draft.files().clone();
        tools.keep_own(tool_id, files, based_on, asked).await?;
        Ok(Some(Finished::Kept))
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
                let (_, _, copy) = rendered.as_mut().expect("it was just made");
                copy.answer(call)?
            }
        };
        Ok(answered)
    }
}

#[cfg(test)]
mod tests;

//! The tool editor on this device. Each open editor has the coding agent's
//! session, its draft of the tool's files, and a stand-in backend the draft
//! runs on: a copy of the tool's data, judged by the draft's rules, that
//! nothing leaves. The interface asks for a change or asks a question, one
//! at a time; a change can be stopped, and leaves nothing then. When the
//! person is done the draft becomes an edit of the tool, or, if the editor
//! began from nothing, a new tool of this device's.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use futures::{Stream, StreamExt};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::{Notify, watch};
use tool::{
    Tool, ToolBundle,
    api::{self, Log, Member},
};
use tool_editor::{Change, Conflict, Editor, EditorError, MockBackend, MockTopic, Model, blank};

use crate::{
    renders::{AskToRender, PageShown, Renders},
    tools::{EditOutcome, RequestBundles, Tools, ToolsError, off_the_runtime},
};

/// What a new tool's name may be.
const MAX_NAME_CHARS: usize = 80;

#[derive(thiserror::Error, Debug)]
pub enum EditorsError {
    #[error("this build has no agent gateway to reach the tool editor's models through")]
    NoGateway,
    #[error("that tool editor is not open")]
    NotEditing,
    #[error("the tool editor is busy with another request")]
    Busy,
    #[error("stopped")]
    Stopped,
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Editor(#[from] EditorError),
    #[error(transparent)]
    Tools(#[from] ToolsError),
}

/// What became of a draft when the person was done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Finished {
    /// It began from nothing: it is a new tool of this device's.
    #[serde(rename_all = "camelCase")]
    Created { tool_id: String },
    /// The author's edit: it is the tool's newest version.
    Published,
    /// Anyone else's: it went to the author as a change request, and runs
    /// nowhere until the author accepts it.
    Requested,
    /// A change request the author tried: it is the tool's newest version.
    Accepted,
}

/// What came of bringing over the files a change request and the newest
/// version both changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolved {
    /// What the coding agent did, if it was asked to.
    pub change: Option<Change>,
    /// The files whose side of the request did not come over: they are as
    /// the newest version has them.
    pub left_out: Vec<String>,
}

/// A change request the author tries in the editor.
struct TriedRequest {
    hash: String,
    bundles: RequestBundles,
}

struct Session {
    /// The tool being edited; none for a tool made from nothing.
    tool_id: Option<String>,
    /// The change request the draft is, when the author tries one.
    change_request: Option<TriedRequest>,
    /// What of the request is still for the coding agent to bring over.
    conflicts: Mutex<Vec<Conflict>>,
    editor: tokio::sync::Mutex<Editor>,
    /// The draft as it is shown: the files after the last finished change.
    /// Apart from the editor, which is held for as long as a request runs.
    shown: Mutex<Arc<ToolBundle>>,
    backend: tokio::sync::Mutex<MockBackend>,
    /// Told each time the stand-in backend may have changed, so whatever
    /// watches it reads it again.
    backend_changed: watch::Sender<()>,
    /// A copy of the stand-in backend for the render a check asked for, on
    /// the files it renders, and the request it is for: what the draft on
    /// show runs on is the last finished change.
    rendered: tokio::sync::Mutex<Option<(u64, MockBackend)>>,
    rendered_changed: watch::Sender<()>,
    stop: Notify,
}

impl Session {
    /// Waits for a request to the editor, unless `stop` comes first.
    async fn unless_stopped<T>(
        &self,
        request: impl Future<Output = Result<T, EditorError>>,
    ) -> Result<T, EditorsError> {
        tokio::select! {
            done = request => Ok(done?),
            () = self.stop.notified() => Err(EditorsError::Stopped),
        }
    }
}

/// Which of an editor's stand-in backends answers the tool API: the one the
/// draft on show runs on, or the copy a check's render runs on.
#[derive(Clone, Copy, Debug)]
pub enum StandIn {
    Shown,
    Rendered,
}

/// Every tool editor open on this device.
pub struct Editors {
    /// The coding model, where the build has an agent gateway to reach it
    /// through.
    model: Option<Arc<dyn Model>>,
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
    let name: String = asked.trim().chars().take(MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err(EditorsError::Refused("a tool needs a name".to_string()));
    }
    Ok(name)
}

async fn compiled(files: ToolBundle) -> Result<Arc<Tool>, EditorsError> {
    let tool = off_the_runtime(move || Ok(files.compile()?)).await?;
    Ok(Arc::new(tool))
}

fn not_trying_a_request() -> EditorsError {
    EditorsError::Refused("this editor is not trying a change request".to_string())
}

/// Shows the draft as the change left it, running on its rules.
async fn show(session: &Session, editor: &Editor, change: &Change) -> Result<(), EditorsError> {
    if change.changed {
        *locked(&session.shown) = Arc::new(editor.draft().clone());
        // It passed the check as this version, so it compiles.
        let next = compiled(editor.next_version()).await?;
        session.backend.lock().await.use_tool(next);
        session.backend_changed.send_replace(());
    }
    Ok(())
}

impl Editors {
    /// Without `rendering_in`, a check renders nothing, and says so.
    pub fn new(model: Option<Arc<dyn Model>>) -> Self {
        Editors {
            model,
            sessions: Mutex::default(),
            renders: Renders::new(None),
        }
    }

    /// Has each check render the draft through `ask`.
    pub fn rendering_in(mut self, ask: AskToRender) -> Self {
        self.renders = Renders::new(Some(ask));
        self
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

    fn model(&self) -> Result<Arc<dyn Model>, EditorsError> {
        self.model.clone().ok_or(EditorsError::NoGateway)
    }

    fn start(
        &self,
        editor_id: String,
        tool_id: Option<String>,
        editor: Editor,
        backend: MockBackend,
        change_request: Option<(TriedRequest, Vec<Conflict>)>,
    ) -> String {
        let (change_request, conflicts) = change_request.unzip();
        let session = Session {
            tool_id,
            change_request,
            conflicts: Mutex::new(conflicts.unwrap_or_default()),
            shown: Mutex::new(Arc::new(editor.draft().clone())),
            editor: tokio::sync::Mutex::new(editor),
            backend: tokio::sync::Mutex::new(backend),
            backend_changed: watch::Sender::new(()),
            rendered: tokio::sync::Mutex::default(),
            rendered_changed: watch::Sender::new(()),
            stop: Notify::new(),
        };
        locked(&self.sessions).insert(editor_id.clone(), Arc::new(session));
        editor_id
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data. Gives the editor's id.
    pub async fn open(&self, tools: &Tools, tool_id: &str) -> Result<String, EditorsError> {
        self.open_on(tools, tool_id, None).await
    }

    /// Starts trying a change request on the tool, as its author: the draft
    /// is the request brought onto the newest version, on a copy of the
    /// tool's data. Gives the editor's id.
    pub async fn open_change_request(
        &self,
        tools: &Tools,
        tool_id: &str,
        change_request: &str,
    ) -> Result<String, EditorsError> {
        self.model()?;
        let bundles = tools
            .change_request_bundles(tool_id, change_request)
            .await?;
        let tried = TriedRequest {
            hash: change_request.to_string(),
            bundles,
        };
        self.open_on(tools, tool_id, Some(tried)).await
    }

    async fn open_on(
        &self,
        tools: &Tools,
        tool_id: &str,
        change_request: Option<TriedRequest>,
    ) -> Result<String, EditorsError> {
        let model = self.model()?;
        let running = tools.get(tool_id).await?;
        if running.genesis().is_none() {
            return Err(ToolsError::Refused("this tool is nobody's yet".to_string()).into());
        }
        let me = tools.me()?;
        let mut backend = MockBackend::new(me.clone(), running.clone());
        for data in tools.data(tool_id).await? {
            let topic = MockTopic {
                id: data.topic.id.to_string(),
                topic_type: data.topic.topic_type,
                key: data.topic.key,
            };
            let mut members = data.members;
            // A private topic whose members are not at hand: in the editor
            // the person may still try everything in it.
            if members.is_empty() && running.is_private(&topic.topic_type) == Some(true) {
                members.push(Member {
                    member: me.clone(),
                    access: "manage".to_string(),
                });
            }
            backend.copy_in(topic, data.ops, members);
        }
        let editor_id = new_editor_id();
        let renderer = self.renders.for_editor(&editor_id);
        let mut editor = Editor::new(model, renderer, running.clone());
        let change_request = match change_request {
            None => None,
            Some(tried) => {
                let RequestBundles { base, requested } = &tried.bundles;
                let merged = tool_editor::merge(base, running.bundle(), requested);
                editor = editor.with_draft(merged.files);
                // Until its conflicts are resolved it may not compile: it then
                // runs on the version's rules.
                if let Ok(draft) = compiled(editor.next_version()).await {
                    backend.use_tool(draft);
                }
                Some((tried, merged.conflicts))
            }
        };
        let tool_id = Some(tool_id.to_string());
        Ok(self.start(editor_id, tool_id, editor, backend, change_request))
    }

    /// Starts editing a tool that does not exist yet: a blank one called
    /// `name`, with no data. It becomes a tool only when the person is done.
    /// Gives the editor's id.
    pub async fn create(&self, tools: &Tools, name: &str) -> Result<String, EditorsError> {
        let model = self.model()?;
        let running = compiled(blank(&tool_name(name)?)).await?;
        let backend = MockBackend::new(tools.me()?, running.clone());
        // A tool made from nothing begins with a name for the time being.
        let editor_id = new_editor_id();
        let renderer = self.renders.for_editor(&editor_id);
        let editor = Editor::new(model, renderer, running).with_placeholder_name();
        Ok(self.start(editor_id, None, editor, backend, None))
    }

    /// Calls the draft `name`, at once, also while a change runs: then it is
    /// renamed once the change is over. Gives the name as it was kept.
    pub async fn rename(&self, editor_id: &str, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        let session = self.session(editor_id)?;
        let mut editor = session.editor.lock().await;
        editor.rename(&name)?;
        *locked(&session.shown) = Arc::new(editor.draft().clone());
        Ok(name)
    }

    /// One file of the editor's draft, as it is after the last finished
    /// change.
    pub fn draft_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let session = self.session(editor_id).ok()?;
        let shown = locked(&session.shown).clone();
        shown.files().get(path).cloned()
    }

    /// A blob the draft stored in the editor's stand-in backend.
    pub async fn draft_blob(
        &self,
        editor_id: &str,
        blob: &tool::BlobHash,
    ) -> Option<crate::tool_protocol::ShownBlob> {
        let session = self.session(editor_id).ok()?;
        let (bytes, mime) = session.backend.lock().await.blob(blob)?;
        Some((bytes, Some(mime)))
    }

    /// Changes the draft as asked: always an edit, never an answer alone.
    /// Refused while another request runs. If it is stopped, the draft is as
    /// it was before.
    pub async fn request_change(
        &self,
        editor_id: &str,
        request: &str,
    ) -> Result<Change, EditorsError> {
        let session = self.session(editor_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        let change = session
            .unless_stopped(editor.request_change(request))
            .await?;
        show(&session, &editor, &change).await?;
        Ok(change)
    }

    /// Has the coding agent bring over the files a change request and the
    /// newest version both changed, once, as the first change of an editor
    /// trying one. If it can't, or is stopped, those files stay as the newest
    /// version has them.
    pub async fn resolve(&self, editor_id: &str) -> Result<Resolved, EditorsError> {
        let session = self.session(editor_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        let conflicts = std::mem::take(&mut *locked(&session.conflicts));
        let paths = || {
            conflicts
                .iter()
                .map(|conflict| conflict.path.clone())
                .collect()
        };
        if conflicts.is_empty() {
            return Ok(Resolved {
                change: None,
                left_out: Vec::new(),
            });
        }
        let change = match session.unless_stopped(editor.resolve(&conflicts)).await {
            Ok(change) => change,
            Err(error) => {
                log::warn!("The change request's conflicts were not resolved: {error}");
                return Ok(Resolved {
                    change: None,
                    left_out: paths(),
                });
            }
        };
        show(&session, &editor, &change).await?;
        Ok(Resolved {
            left_out: if change.changed { Vec::new() } else { paths() },
            change: Some(change),
        })
    }

    /// Turns down the change request the editor tries, and closes it.
    pub async fn decline(&self, tools: &Tools, editor_id: &str) -> Result<(), EditorsError> {
        let session = self.session(editor_id)?;
        let (Some(tool_id), Some(tried)) = (&session.tool_id, &session.change_request) else {
            return Err(not_trying_a_request());
        };
        tools.decline_change_request(tool_id, &tried.hash).await?;
        self.discard(editor_id);
        Ok(())
    }

    /// Has the coding agent tell the author what the change request the
    /// editor tries does, from what its files change: whoever asked says
    /// nothing of it. Like a question, it changes nothing.
    pub async fn describe(&self, editor_id: &str) -> Result<String, EditorsError> {
        let session = self.session(editor_id)?;
        let Some(tried) = &session.change_request else {
            return Err(not_trying_a_request());
        };
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        let RequestBundles { base, requested } = &tried.bundles;
        session
            .unless_stopped(editor.describe(base, requested))
            .await
    }

    /// Answers a question about the tool as the draft has it; nothing
    /// changes. Refused while another request runs.
    pub async fn ask(&self, editor_id: &str, question: &str) -> Result<String, EditorsError> {
        let session = self.session(editor_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        session.unless_stopped(editor.ask(question)).await
    }

    /// Stops the request that runs in the editor, if one does.
    pub fn stop(&self, editor_id: &str) {
        if let Ok(session) = self.session(editor_id) {
            session.stop.notify_waiters();
        }
    }

    /// Drops the editor's draft, its data and everything said.
    pub fn discard(&self, editor_id: &str) {
        let closed = locked(&self.sessions).remove(editor_id);
        if let Some(session) = closed {
            session.stop.notify_waiters();
        }
    }

    /// The person is done. The draft of a tool becomes one edit of it: the
    /// author's a new version, anyone else's a change request. A change
    /// request the author tried is
    /// accepted, as the draft has it. The draft of a tool that began from
    /// nothing becomes a tool of this device's. Gives nothing if no change
    /// was made. What was written in the editor's stand-in backend goes
    /// nowhere. If the draft is refused it stays, to try again or discard.
    pub async fn finish(
        &self,
        tools: &Tools,
        editor_id: &str,
    ) -> Result<Option<Finished>, EditorsError> {
        let session = self.session(editor_id)?;
        let editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        if let (Some(tool_id), Some(tried)) = (&session.tool_id, &session.change_request) {
            let draft = editor.draft().clone();
            tools
                .accept_change_request(tool_id, &tried.hash, draft)
                .await?;
            self.discard(editor_id);
            return Ok(Some(Finished::Accepted));
        }
        // Nothing to hand in, also when changes undid each other.
        if !editor.is_changed() {
            self.discard(editor_id);
            return Ok(None);
        }
        let finished = match &session.tool_id {
            Some(tool_id) => match tools.edit(tool_id, editor.draft().clone()).await? {
                EditOutcome::Published { .. } => Finished::Published,
                EditOutcome::Requested { .. } => Finished::Requested,
            },
            None => {
                let Ok(checked) = tools.check(editor.draft().clone()).await? else {
                    return Err(EditorsError::Refused(
                        "a tool that is nobody's yet can't be installed already".to_string(),
                    ));
                };
                Finished::Created {
                    tool_id: tools.install(checked).await?,
                }
            }
        };
        self.discard(editor_id);
        Ok(Some(finished))
    }

    /// Answers a call through the tool API, from the editor's stand-in
    /// backend: the draft on show's, or the copy a render runs on.
    pub async fn call(
        &self,
        editor_id: &str,
        stand_in: StandIn,
        method: &str,
        args: &[Value],
    ) -> Result<Value, EditorsError> {
        let session = self.session(editor_id)?;
        let answer = match stand_in {
            StandIn::Shown => {
                let answer = api::call(&mut *session.backend.lock().await, method, args).await;
                session.backend_changed.send_replace(());
                answer
            }
            StandIn::Rendered => {
                let mut rendered = self.rendered(&session, editor_id).await?;
                let (_, backend) = rendered.as_mut().expect("it was just made");
                let answer = api::call(backend, method, args).await;
                session.rendered_changed.send_replace(());
                answer
            }
        };
        answer.map_err(EditorsError::Refused)
    }

    /// The copy of the stand-in backend that the render going on runs on,
    /// made on the first call of each render: a copy of what was written in
    /// the editor, on the rules of the files rendered.
    async fn rendered<'a>(
        &self,
        session: &'a Session,
        editor_id: &str,
    ) -> Result<tokio::sync::MutexGuard<'a, Option<(u64, MockBackend)>>, EditorsError> {
        let Some((request, files)) = self.renders.being_rendered(editor_id) else {
            return Err(EditorsError::Refused(
                "nothing of this editor is being rendered".to_string(),
            ));
        };
        let mut rendered = session.rendered.lock().await;
        if rendered.as_ref().map(|(made_for, _)| *made_for) != Some(request) {
            let mut copy = session.backend.lock().await.clone();
            let next = compiled((*files).clone().as_version_after(copy.tool())).await?;
            copy.use_tool(next);
            *rendered = Some((request, copy));
            session.rendered_changed.send_replace(());
        }
        Ok(rendered)
    }

    /// Every author's log in a topic of the editor's stand-in backend, the
    /// way the app watches a tool's network: all of them first, then only
    /// what each author added since.
    pub async fn watch_logs(
        &self,
        editor_id: &str,
        stand_in: StandIn,
        topic: String,
    ) -> Result<impl Stream<Item = Vec<Log>> + Send + use<>, EditorsError> {
        let logs = self
            .watch(editor_id, stand_in, move |backend| backend.logs(&topic))
            .await?;
        let mut sent_ops: HashMap<String, usize> = HashMap::new();
        let mut sent_any = false;
        Ok(logs.filter_map(move |logs| {
            let added: Vec<Log> = logs
                .into_iter()
                .filter_map(|log| {
                    let sent = sent_ops.entry(log.author.clone()).or_default();
                    let ops = log.ops.get(*sent..).unwrap_or_default().to_vec();
                    *sent = (*sent).max(log.ops.len());
                    let author = log.author;
                    (!ops.is_empty()).then_some(Log { author, ops })
                })
                .collect();
            let worth_sending = !sent_any || !added.is_empty();
            sent_any = true;
            std::future::ready(worth_sending.then_some(added))
        }))
    }

    /// Who is in a private topic of the editor's stand-in backend, now and
    /// each time it changes.
    pub async fn watch_members(
        &self,
        editor_id: &str,
        stand_in: StandIn,
        topic: String,
    ) -> Result<impl Stream<Item = Vec<Member>> + Send + use<>, EditorsError> {
        let members = self
            .watch(editor_id, stand_in, move |backend| backend.members(&topic))
            .await?;
        let mut sent: Option<Vec<Member>> = None;
        Ok(members.filter_map(move |members| {
            let changed = sent.as_ref() != Some(&members);
            sent = Some(members.clone());
            std::future::ready(changed.then_some(members))
        }))
    }

    /// What `read` finds in the editor's stand-in backend, now and each time
    /// it may have changed, until the editor closes. A read that fails is
    /// left out: what it looks for may be there after the next call.
    async fn watch<T, F>(
        &self,
        editor_id: &str,
        stand_in: StandIn,
        read: F,
    ) -> Result<impl Stream<Item = T> + Send + use<T, F>, EditorsError>
    where
        T: Send + 'static,
        F: Fn(&MockBackend) -> Result<T, String> + Send + 'static,
    {
        let session = self.session(editor_id)?;
        let mut changed = match stand_in {
            StandIn::Shown => session.backend_changed.subscribe(),
            StandIn::Rendered => {
                // A render's page may watch before it calls anything.
                drop(self.rendered(&session, editor_id).await?);
                session.rendered_changed.subscribe()
            }
        };
        // The editor may close while this is watched.
        let session = Arc::downgrade(&session);
        Ok(async_stream::stream! {
            loop {
                let Some(open) = session.upgrade() else {
                    break;
                };
                let found = match stand_in {
                    StandIn::Shown => {
                        let backend = open.backend.lock().await;
                        read(&backend)
                    }
                    StandIn::Rendered => {
                        let rendered = open.rendered.lock().await;
                        match &*rendered {
                            Some((_, backend)) => read(backend),
                            None => Err("the render is over".to_string()),
                        }
                    }
                };
                drop(open);
                match found {
                    Ok(value) => yield value,
                    Err(error) => log::warn!("Something the draft watches could not be read: {error}"),
                }
                if changed.changed().await.is_err() {
                    break;
                }
            }
        })
    }
}

#[cfg(test)]
mod tests;

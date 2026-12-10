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
    time::Duration,
};

use serde::Serialize;
use serde_json::Value;
use tokio::sync::Notify;
use tool::{Tool, ToolBundle};
use tool_editor::{
    Editor, EditorError, GatewayModel, MockBackend, MockLog, MockMember, MockTopic, Model, blank,
};

use crate::tools::{EditOutcome, Tools, ToolsError};

/// What a new tool's name may be.
const MAX_NAME_CHARS: usize = 80;
/// How long the agent gateway may take to mint a voice session.
const VOICE_PATIENCE: Duration = Duration::from_secs(15);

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
    #[error("voice is not available: {0}")]
    NoVoice(String),
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Editor(#[from] EditorError),
    #[error(transparent)]
    Tools(#[from] ToolsError),
}

/// What came of a change request, for the interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeTold {
    /// What the coding model says it did, for the person.
    pub said: String,
    /// Whether the tool on show is other than before.
    pub changed: bool,
    /// How many things written in the editor the changed rules refuse, and
    /// so are gone from it.
    pub dropped: usize,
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
    /// Anyone else's: it went to the author. `applied` if it runs on this
    /// device meanwhile, which only an edit of the look does.
    Requested { applied: bool },
}

/// Tells the interface that what a topic of an editor's stand-in backend
/// holds changed: the editor's id, and the topic's.
pub type DataChanged = Arc<dyn Fn(&str, &str) + Send + Sync>;

struct Session {
    /// The tool being edited; none for a tool made from nothing.
    tool_id: Option<String>,
    editor: tokio::sync::Mutex<Editor>,
    /// The draft as it is shown: the files after the last finished change.
    /// Apart from the editor, which is held for as long as a request runs.
    shown: Mutex<Arc<ToolBundle>>,
    backend: Mutex<MockBackend>,
    stop: Notify,
}

/// Every tool editor open on this device.
pub struct Editors {
    gateway_url: Option<String>,
    model: Option<Arc<dyn Model>>,
    http: reqwest::Client,
    data_changed: DataChanged,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("nothing panics while holding it")
}

async fn compiled(files: ToolBundle) -> Result<Arc<Tool>, EditorsError> {
    let compiling = tokio::task::spawn_blocking(move || files.compile());
    let tool = compiling
        .await
        .map_err(|error| EditorsError::Refused(error.to_string()))?;
    Ok(Arc::new(tool.map_err(ToolsError::from)?))
}

impl Editors {
    /// `gateway_url` is where the agent gateway that holds the models' keys
    /// answers.
    pub fn new(gateway_url: Option<String>, data_changed: DataChanged) -> Self {
        let model = gateway_url
            .as_deref()
            .map(|url| Arc::new(GatewayModel::new(url)) as Arc<dyn Model>);
        Editors {
            gateway_url,
            model,
            http: reqwest::Client::new(),
            data_changed,
            sessions: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn with_model(model: Arc<dyn Model>) -> Self {
        Editors {
            gateway_url: None,
            model: Some(model),
            http: reqwest::Client::new(),
            data_changed: Arc::new(|_, _| {}),
            sessions: Mutex::default(),
        }
    }

    fn session(&self, editor_id: &str) -> Result<Arc<Session>, EditorsError> {
        let session = locked(&self.sessions).get(editor_id).cloned();
        session.ok_or(EditorsError::NotEditing)
    }

    fn start(
        &self,
        tool_id: Option<String>,
        running: Arc<Tool>,
        backend: MockBackend,
    ) -> Result<String, EditorsError> {
        let model = self.model.clone().ok_or(EditorsError::NoGateway)?;
        let editor = Editor::new(model, running);
        let session = Session {
            tool_id,
            shown: Mutex::new(Arc::new(editor.draft().clone())),
            editor: tokio::sync::Mutex::new(editor),
            backend: Mutex::new(backend),
            stop: Notify::new(),
        };
        let editor_id = uuid::Uuid::new_v4().to_string();
        locked(&self.sessions).insert(editor_id.clone(), Arc::new(session));
        Ok(editor_id)
    }

    /// Starts editing the tool as this device runs it: a draft of its files,
    /// on a copy of its data. Gives the editor's id.
    pub async fn open(&self, tools: &Tools, tool_id: &str) -> Result<String, EditorsError> {
        if self.model.is_none() {
            return Err(EditorsError::NoGateway);
        }
        let running = tools.get(tool_id).await?;
        if running.origin().is_none() {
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
            let mut members: Vec<MockMember> = data
                .members
                .into_iter()
                .map(|member| MockMember {
                    member: member.member,
                    access: member.access,
                })
                .collect();
            // A private topic whose members are not at hand: in the editor
            // the person may still try everything in it.
            if members.is_empty() && running.is_private(&topic.topic_type) == Some(true) {
                members.push(MockMember {
                    member: me.clone(),
                    access: "manage".to_string(),
                });
            }
            backend.copy_in(topic, data.ops, members);
        }
        let offered = serde_json::to_value(tools.carried_over(tool_id)?);
        backend.offer(offered.map_err(|error| EditorsError::Refused(error.to_string()))?);
        self.start(Some(tool_id.to_string()), running, backend)
    }

    /// Starts editing a tool that does not exist yet: a blank one called
    /// `name`, with no data. It becomes a tool only when the person is done.
    /// Gives the editor's id.
    pub async fn create(&self, tools: &Tools, name: &str) -> Result<String, EditorsError> {
        let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
        if name.is_empty() {
            return Err(EditorsError::Refused("a tool needs a name".to_string()));
        }
        let running = compiled(blank(&name)).await?;
        let backend = MockBackend::new(tools.me()?, running.clone());
        self.start(None, running, backend)
    }

    /// One file of the editor's draft, as it is after the last finished
    /// change.
    pub fn draft_file(&self, editor_id: &str, path: &str) -> Option<Vec<u8>> {
        let session = self.session(editor_id).ok()?;
        let shown = locked(&session.shown).clone();
        shown.files().get(path).cloned()
    }

    /// Changes the draft as asked: always an edit, never an answer alone.
    /// Refused while another request runs. If it is stopped, the draft is as
    /// it was before.
    pub async fn request_change(
        &self,
        editor_id: &str,
        request: &str,
    ) -> Result<ChangeTold, EditorsError> {
        let session = self.session(editor_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        let change = tokio::select! {
            change = editor.request_change(request) => change?,
            () = session.stop.notified() => return Err(EditorsError::Stopped),
        };
        let mut dropped = 0;
        if change.changed {
            *locked(&session.shown) = Arc::new(editor.draft().clone());
            // It passed the check as this version, so it compiles.
            let next = compiled(editor.next_version()).await?;
            dropped = locked(&session.backend).use_tool(next);
        }
        Ok(ChangeTold {
            said: change.said,
            changed: change.changed,
            dropped,
        })
    }

    /// Answers a question about the tool as the draft has it; nothing
    /// changes. Refused while another request runs.
    pub async fn ask(&self, editor_id: &str, question: &str) -> Result<String, EditorsError> {
        let session = self.session(editor_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        tokio::select! {
            answer = editor.ask(question) => Ok(answer?),
            () = session.stop.notified() => Err(EditorsError::Stopped),
        }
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
    /// author's a new version, anyone else's a change request that says what
    /// each change came back saying. The draft of a tool that began from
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
        // Nothing to hand in, also when changes undid each other.
        if !editor.is_changed() {
            self.discard(editor_id);
            return Ok(None);
        }
        let finished = match &session.tool_id {
            Some(tool_id) => {
                let summary: String = editor
                    .changes()
                    .join(" ")
                    .chars()
                    .take(tool_node::MAX_SUMMARY_CHARS)
                    .collect();
                let edited = tools.edit(tool_id, editor.draft().clone(), &summary);
                match edited.await? {
                    EditOutcome::Published { .. } => Finished::Published,
                    EditOutcome::Requested { applied, .. } => Finished::Requested { applied },
                }
            }
            None => {
                let zip = editor.draft().to_zip().map_err(ToolsError::from)?;
                let Ok(checked) = tools.check(zip).await? else {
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

    /// Answers a call the draft on show makes through the tool API, from the
    /// editor's stand-in backend.
    pub fn call(
        &self,
        editor_id: &str,
        method: &str,
        args: &[Value],
    ) -> Result<Value, EditorsError> {
        let session = self.session(editor_id)?;
        let answer = locked(&session.backend).call(method, args);
        let answer = answer.map_err(EditorsError::Refused)?;
        if MockBackend::changes_data(method)
            && let Some(topic) = args.first().and_then(Value::as_str)
        {
            (self.data_changed)(editor_id, topic);
        }
        Ok(answer)
    }

    /// Every author's log in a topic of the editor's stand-in backend.
    pub fn logs(&self, editor_id: &str, topic: &str) -> Result<Vec<MockLog>, EditorsError> {
        let session = self.session(editor_id)?;
        let logs = locked(&session.backend).logs(topic);
        logs.map_err(EditorsError::Refused)
    }

    /// Who is in a private topic of the editor's stand-in backend.
    pub fn members(&self, editor_id: &str, topic: &str) -> Result<Vec<MockMember>, EditorsError> {
        let session = self.session(editor_id)?;
        let members = locked(&session.backend).members(topic);
        members.map_err(EditorsError::Refused)
    }

    /// What the interface needs to talk to the voice model directly, as the
    /// agent gateway hands it out: which provider, where, and a token for
    /// one session.
    pub async fn voice_session(&self) -> Result<Value, EditorsError> {
        let gateway = self.gateway_url.as_deref().ok_or(EditorsError::NoGateway)?;
        let no_voice = |why: String| EditorsError::NoVoice(why);
        let answer = self
            .http
            .post(format!("{}/voice/session", gateway.trim_end_matches('/')))
            .timeout(VOICE_PATIENCE)
            .send()
            .await
            .map_err(|error| no_voice(error.to_string()))?;
        let status = answer.status();
        let body: Value = answer
            .json()
            .await
            .map_err(|error| no_voice(error.to_string()))?;
        if !status.is_success() {
            let told = body.get("error").and_then(Value::as_str);
            return Err(no_voice(
                told.unwrap_or("the agent gateway refused").to_string(),
            ));
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests;

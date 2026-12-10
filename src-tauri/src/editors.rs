//! The tool editor on this device: for each tool being edited, the coding
//! agent's session and its draft. The interface asks for a change or asks a
//! question, one at a time; a change can be stopped, and leaves nothing
//! then. The draft is shown as the tool while it is edited, and becomes an
//! edit of the tool when the person is done.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::Serialize;
use serde_json::Value;
use tokio::sync::Notify;
use tool::ToolBundle;
use tool_editor::{Editor, EditorError, GatewayModel, Model};

use crate::tools::{EditOutcome, Tools, ToolsError};

#[derive(thiserror::Error, Debug)]
pub enum EditorsError {
    #[error("this build has no agent gateway to reach the tool editor's models through")]
    NoGateway,
    #[error("the tool is not open in the tool editor")]
    NotEditing,
    #[error("the tool editor is busy with another request")]
    Busy,
    #[error("stopped")]
    Stopped,
    #[error("voice is not available: {0}")]
    NoVoice(String),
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
}

struct Session {
    editor: tokio::sync::Mutex<Editor>,
    /// The draft as it is shown: the files after the last finished change.
    /// Apart from the editor, which is held for as long as a request runs.
    shown: Mutex<Arc<ToolBundle>>,
    stop: Notify,
}

/// How long the agent gateway may take to mint a voice session.
const VOICE_PATIENCE: Duration = Duration::from_secs(15);

/// Every tool being edited on this device.
pub struct Editors {
    gateway_url: Option<String>,
    model: Option<Arc<dyn Model>>,
    http: reqwest::Client,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
}

impl Editors {
    /// `gateway_url` is where the agent gateway that holds the models' keys answers.
    pub fn new(gateway_url: Option<String>) -> Self {
        let model = gateway_url
            .as_deref()
            .map(|url| Arc::new(GatewayModel::new(url)) as Arc<dyn Model>);
        Editors {
            gateway_url,
            model,
            http: reqwest::Client::new(),
            sessions: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn with_model(model: Arc<dyn Model>) -> Self {
        Editors {
            gateway_url: None,
            model: Some(model),
            http: reqwest::Client::new(),
            sessions: Mutex::default(),
        }
    }

    fn session(&self, tool_id: &str) -> Result<Arc<Session>, EditorsError> {
        let sessions = self.sessions.lock().expect("no panic while held");
        sessions
            .get(tool_id)
            .cloned()
            .ok_or(EditorsError::NotEditing)
    }

    fn close(&self, tool_id: &str) -> Option<Arc<Session>> {
        let mut sessions = self.sessions.lock().expect("no panic while held");
        sessions.remove(tool_id)
    }

    /// Starts editing the tool as this device runs it, with a draft of its
    /// own and nothing said yet. A session the tool had is dropped.
    pub async fn open(&self, tools: &Tools, tool_id: &str) -> Result<(), EditorsError> {
        let model = self.model.clone().ok_or(EditorsError::NoGateway)?;
        let running = tools.get(tool_id).await?;
        if running.origin().is_none() {
            return Err(ToolsError::Refused("this tool is nobody's yet".to_string()).into());
        }
        let editor = Editor::new(model, running);
        let session = Session {
            shown: Mutex::new(Arc::new(editor.draft().clone())),
            editor: tokio::sync::Mutex::new(editor),
            stop: Notify::new(),
        };
        if let Some(previous) = self.close(tool_id) {
            previous.stop.notify_waiters();
        }
        let mut sessions = self.sessions.lock().expect("no panic while held");
        sessions.insert(tool_id.to_string(), Arc::new(session));
        Ok(())
    }

    /// One file of the tool's draft, as it is after the last finished change.
    pub fn draft_file(&self, tool_id: &str, path: &str) -> Option<Vec<u8>> {
        let session = self.session(tool_id).ok()?;
        let shown = session.shown.lock().expect("no panic while held").clone();
        shown.files().get(path).cloned()
    }

    /// Changes the draft as asked: always an edit, never an answer alone.
    /// Refused while another request runs. If it is stopped, the draft is as
    /// it was before.
    pub async fn request_change(
        &self,
        tool_id: &str,
        request: &str,
    ) -> Result<ChangeTold, EditorsError> {
        let session = self.session(tool_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        let change = tokio::select! {
            change = editor.request_change(request) => change?,
            () = session.stop.notified() => return Err(EditorsError::Stopped),
        };
        if change.changed {
            *session.shown.lock().expect("no panic while held") = Arc::new(editor.draft().clone());
        }
        Ok(ChangeTold {
            said: change.said,
            changed: change.changed,
        })
    }

    /// Answers a question about the tool as the draft has it; nothing
    /// changes. Refused while another request runs.
    pub async fn ask(&self, tool_id: &str, question: &str) -> Result<String, EditorsError> {
        let session = self.session(tool_id)?;
        let mut editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        tokio::select! {
            answer = editor.ask(question) => Ok(answer?),
            () = session.stop.notified() => Err(EditorsError::Stopped),
        }
    }

    /// Stops the request that runs for the tool, if one does.
    pub fn stop(&self, tool_id: &str) {
        if let Ok(session) = self.session(tool_id) {
            session.stop.notify_waiters();
        }
    }

    /// Drops the tool's draft and everything said.
    pub fn discard(&self, tool_id: &str) {
        if let Some(session) = self.close(tool_id) {
            session.stop.notify_waiters();
        }
    }

    /// The person is done: the draft becomes one edit of the tool, the
    /// author's a new version, anyone else's a change request that says what
    /// each change came back saying. Gives nothing if no change was made.
    /// If the edit is refused the draft stays, to try again or discard.
    pub async fn finish(
        &self,
        tools: &Tools,
        tool_id: &str,
    ) -> Result<Option<EditOutcome>, EditorsError> {
        let session = self.session(tool_id)?;
        let editor = session.editor.try_lock().map_err(|_| EditorsError::Busy)?;
        if editor.changes().is_empty() {
            self.close(tool_id);
            return Ok(None);
        }
        let summary: String = editor
            .changes()
            .join(" ")
            .chars()
            .take(tool_node::MAX_SUMMARY_CHARS)
            .collect();
        let outcome = tools
            .edit(tool_id, editor.draft().clone(), &summary)
            .await?;
        self.close(tool_id);
        Ok(Some(outcome))
    }

    /// What the interface needs to talk to the voice model directly, as the
    /// gateway hands it out: which provider, where, and a token for one
    /// session.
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
            return Err(no_voice(told.unwrap_or("the gateway refused").to_string()));
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests;

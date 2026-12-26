//! One open tool editor: the draft of a tool's files, the coding agent's
//! attempt at the request that runs, and a simulated backend the draft runs
//! on, which nothing leaves.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tool::{BundleHash, OpHash, ToolId, api::ApiCall};
use tool_editor::{
    AnswerWithEvents, Attempt, AttemptError, ChangedTool, Conflict, Draft, INSTRUCTIONS, OtherTool,
    Request, SimulatedBackend,
};
use tools_runtime::{ChangeRequestBundles, ToolsRuntime, ToolsRuntimeError, run_blocking};

use super::{
    AgentRequest, AttemptStart, ChangedToolInfo, CommitOutcome, EditorMode, EditorsError,
    ShownDraft, compiled, locked, tool_name,
};

pub(super) struct TriedRequest {
    pub(super) hash: OpHash,
    pub(super) bundles: ChangeRequestBundles,
}

/// What an editor edits, which decides what being done makes of the draft.
pub(super) enum EditTarget {
    New,
    Own,
    SomeoneElses,
    ChangeRequest {
        tried: TriedRequest,
        conflicts: Mutex<Vec<Conflict>>,
    },
}

impl EditTarget {
    fn mode(&self) -> EditorMode {
        match self {
            EditTarget::New => EditorMode::Creating,
            EditTarget::Own => EditorMode::Editing,
            EditTarget::SomeoneElses => EditorMode::Suggesting,
            EditTarget::ChangeRequest { .. } => EditorMode::TryingRequest,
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

pub struct Editor {
    target: EditTarget,
    draft: Mutex<Arc<Draft>>,
    running_attempt: Mutex<Option<Arc<RunningAttempt>>>,
    /// Kept with the draft for as long as it is, for the interface to show
    /// again: the interface's to say what it holds.
    conversation: Mutex<Option<Value>>,
    backend: tokio::sync::Mutex<SimulatedBackend>,
}

impl Editor {
    pub(super) fn new(target: EditTarget, draft: Draft, backend: SimulatedBackend) -> Self {
        Editor {
            target,
            draft: Mutex::new(Arc::new(draft)),
            running_attempt: Mutex::default(),
            conversation: Mutex::default(),
            backend: tokio::sync::Mutex::new(backend),
        }
    }

    pub(super) fn mode(&self) -> EditorMode {
        self.target.mode()
    }

    fn tool_id(&self) -> ToolId {
        locked(&self.draft).tool_id()
    }

    /// None while it is being made: it is not one of this device's yet.
    pub fn installed_tool_id(&self) -> Option<ToolId> {
        (!matches!(self.target, EditTarget::New)).then(|| self.tool_id())
    }

    pub fn shown_draft(&self) -> ShownDraft {
        let draft = locked(&self.draft).clone();
        let conflicts = match &self.target {
            EditTarget::ChangeRequest { conflicts, .. } => locked(conflicts)
                .iter()
                .map(|conflict| conflict.path.clone())
                .collect(),
            _ => Vec::new(),
        };
        let changed_tools: Vec<_> = draft.changed_tools().map(ChangedToolInfo::of).collect();
        ShownDraft {
            name: draft.name(),
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            files: draft.files().hash(),
            conflicts,
            changed_tools,
        }
    }

    pub fn draft_file(&self, path: &str) -> Option<Vec<u8>> {
        let draft = locked(&self.draft).clone();
        draft.files().ui_file(path).cloned()
    }

    pub async fn draft_blob(&self, blob: &tool::BlobHash) -> Option<tool_node::ShownBlob> {
        let (bytes, mime) = self.backend.lock().await.blob(blob)?;
        let mime = Some(mime);
        Some(tool_node::ShownBlob { bytes, mime })
    }

    /// Calls the draft `name`, at once, also while a request runs: what the
    /// request calls it does not undo it. Gives the name as it was kept.
    pub async fn rename(&self, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        {
            let mut draft = locked(&self.draft);
            Arc::make_mut(&mut draft).rename(&name)?;
            if let Some(running_attempt) = locked(&self.running_attempt).as_ref() {
                *locked(&running_attempt.renamed) = Some(name.clone());
            }
        }
        // With conflicts still to resolve it may not compile: what is on show
        // then goes on as it was.
        match self.run_draft().await {
            Ok(()) | Err(EditorsError::Tools(ToolsRuntimeError::Tool(_))) => Ok(name),
            Err(error) => Err(error),
        }
    }

    /// Has the draft on show run on what the draft is now.
    async fn run_draft(&self) -> Result<(), EditorsError> {
        // The backend is held from before the draft is read, so whoever is
        // last leaves it on the newest.
        let mut backend = self.backend.lock().await;
        let next = locked(&self.draft).next_version();
        backend.switch_to_version(compiled(next).await?)?;
        Ok(())
    }

    pub async fn answer_draft(&self, call: ApiCall) -> Result<AnswerWithEvents, EditorsError> {
        Ok(self.backend.lock().await.answer(call)?)
    }

    /// Begins what is asked of the coding agent, on a copy of the draft's
    /// files, in place of anything asked before that did not finish.
    pub async fn begin_attempt(
        &self,
        tools: &ToolsRuntime,
        asked: AgentRequest,
    ) -> Result<AttemptStart, EditorsError> {
        self.drop_attempt();
        let mut other_tools = Vec::new();
        for tool in tools.tools_other_than(self.tool_id()).await {
            let is_author = tools.is_author(&tool)?;
            other_tools.push(OtherTool { tool, is_author });
        }
        let draft = locked(&self.draft).clone();
        let resolved;
        let request = match (&asked, &self.target) {
            (AgentRequest::Change { request }, _) => Request::Change(request),
            (AgentRequest::Question { question }, _) => Request::Question(question),
            (AgentRequest::Description, EditTarget::ChangeRequest { tried, .. }) => {
                let ChangeRequestBundles {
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
        *locked(&self.running_attempt) = Some(Arc::new(running_attempt));
        Ok(AttemptStart {
            instructions: INSTRUCTIONS.to_string(),
            opening,
        })
    }

    fn running_attempt(&self) -> Result<Arc<RunningAttempt>, EditorsError> {
        locked(&self.running_attempt)
            .clone()
            .ok_or(EditorsError::NoAttempt)
    }

    /// Does `work` on the attempt that runs, unless it is dropped first.
    pub async fn work_on_attempt<T>(
        &self,
        work: impl AsyncFnOnce(&mut Attempt) -> Result<T, AttemptError>,
    ) -> Result<T, EditorsError> {
        let running_attempt = self.running_attempt()?;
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
        coming: impl Future<Output = T>,
    ) -> Result<T, EditorsError> {
        let running_attempt = self.running_attempt()?;
        tokio::select! {
            came = coming => Ok(came),
            () = running_attempt.dropped.cancelled() => Err(EditorsError::Stopped),
        }
    }

    /// The request finished: the attempt's files become the draft's, and
    /// the draft on show runs on them.
    pub async fn commit(&self) -> Result<CommitOutcome, EditorsError> {
        // The draft is held from before the attempt ends, so a rename
        // meanwhile is either the attempt's to keep or comes after it.
        let changed = {
            let mut draft = locked(&self.draft);
            let running_attempt = self.stop_attempt().ok_or(EditorsError::NoAttempt)?;
            let attempt = running_attempt.attempt.try_lock().map_err(|_| {
                EditorsError::Refused("the coding agent is still at work on it".to_string())
            })?;
            let draft = Arc::make_mut(&mut draft);
            let renamed = locked(&running_attempt.renamed).take();
            attempt.commit(draft, renamed.as_deref())?
        };
        if changed {
            // It passed the check as the tool's next version, so it compiles.
            self.run_draft().await?;
        }
        Ok(CommitOutcome { changed })
    }

    pub fn drop_attempt(&self) {
        self.stop_attempt();
    }

    fn stop_attempt(&self) -> Option<Arc<RunningAttempt>> {
        let running_attempt = locked(&self.running_attempt).take()?;
        running_attempt.dropped.cancel();
        Some(running_attempt)
    }

    pub async fn rendered_file(&self, path: &str) -> Option<Vec<u8>> {
        let running_attempt = self.running_attempt().ok()?;
        let attempt = running_attempt.attempt.lock().await;
        attempt.files().ui_file(path).cloned()
    }

    /// The simulated backend that a render of the attempt's files runs on,
    /// made again whenever they change. The coding model sees what is on the
    /// screen, so it has only what the tool's scenarios write.
    async fn rendered<'a>(
        &self,
        running_attempt: &'a RunningAttempt,
    ) -> Result<tokio::sync::MutexGuard<'a, Rendered>, EditorsError> {
        let next = {
            let attempt = running_attempt.attempt.lock().await;
            attempt.next_version(None)?
        };
        let hash = next.hash();
        let mut rendered = running_attempt.rendered.lock().await;
        if rendered.as_ref().map(|(made_for, _)| *made_for) != Some(hash) {
            let tool = compiled(next).await?;
            let backend =
                run_blocking(move || Ok(SimulatedBackend::with_scenario_data(tool))).await??;
            *rendered = Some((hash, backend));
        }
        Ok(rendered)
    }

    pub async fn answer_render(&self, call: ApiCall) -> Result<AnswerWithEvents, EditorsError> {
        let running_attempt = self.running_attempt()?;
        let mut rendered = self.rendered(&running_attempt).await?;
        let (_, backend) = rendered.as_mut().expect("it was just made");
        Ok(backend.answer(call)?)
    }

    /// Runs the code of `functions/<function_name>/` as the attempt has it, in
    /// the tool being edited or in `other_tool`, and gives its output. The
    /// coding model reads it, so it runs on what the tool's scenarios write.
    pub async fn try_function(
        &self,
        other_tool: Option<ToolId>,
        function_name: &str,
        input: Value,
    ) -> Result<Value, EditorsError> {
        let running_attempt = self.running_attempt()?;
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

    pub fn stored_conversation(&self) -> Option<Value> {
        locked(&self.conversation).clone()
    }

    pub fn store_conversation(&self, conversation: Option<Value>) {
        *locked(&self.conversation) = conversation;
    }

    // Whichever way a draft is handed in, the other tools that change with it
    // go first: once the tool calls their functions, they have them.

    pub async fn create_tool(&self, tools: &ToolsRuntime) -> Result<ToolId, EditorsError> {
        let EditTarget::New = &self.target else {
            return Err(not_of_a_new_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools).await?;
        Ok(tools.create_tool(draft.next_version()).await?)
    }

    pub async fn publish_new_version(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::Own = &self.target else {
            return Err(not_of_ones_own_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools).await?;
        let files = draft.files_on(&*tools.compiled_tool(self.tool_id()).await?);
        tools.publish_new_version(self.tool_id(), files).await?;
        Ok(())
    }

    pub async fn create_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::SomeoneElses = &self.target else {
            return Err(not_of_someone_elses_tool());
        };
        let draft = self.changed_draft_to_hand_in(tools).await?;
        let files = draft.files_on(&*tools.compiled_tool(self.tool_id()).await?);
        tools.create_change_request(self.tool_id(), files).await?;
        Ok(())
    }

    /// Accepts the change request the editor tries, as the draft has it,
    /// changed by the author or not.
    pub async fn accept_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::ChangeRequest { tried, .. } = &self.target else {
            return Err(not_trying_a_request());
        };
        self.save_changed_tools(tools).await?;
        let files = locked(&self.draft).files().clone();
        tools
            .accept_change_request(self.tool_id(), tried.hash, files)
            .await?;
        Ok(())
    }

    pub async fn decline_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::ChangeRequest { tried, .. } = &self.target else {
            return Err(not_trying_a_request());
        };
        tools
            .decline_change_request(self.tool_id(), tried.hash)
            .await?;
        Ok(())
    }

    /// Saves only the other tools that change with a draft that is itself as
    /// it was. Gives those it saved.
    pub async fn save_other_tools(
        &self,
        tools: &ToolsRuntime,
    ) -> Result<Vec<ChangedToolInfo>, EditorsError> {
        if locked(&self.draft).is_changed() {
            return Err(EditorsError::Refused(
                "the draft changed too, and would be lost".to_string(),
            ));
        }
        self.save_changed_tools(tools).await
    }

    /// The draft, once the other tools that change with it are saved. Refused
    /// if it is as it was, also when changes undid each other.
    async fn changed_draft_to_hand_in(
        &self,
        tools: &ToolsRuntime,
    ) -> Result<Arc<Draft>, EditorsError> {
        if !locked(&self.draft).is_changed() {
            return Err(EditorsError::Refused("nothing changed".to_string()));
        }
        self.save_changed_tools(tools).await?;
        Ok(locked(&self.draft).clone())
    }

    /// Saves the other tools that change with the draft: one of the person's
    /// gets a new version, someone else's a change request. Each is then out
    /// of the draft, so that trying again after a failure does not save it
    /// twice. Gives those it saved.
    async fn save_changed_tools(
        &self,
        tools: &ToolsRuntime,
    ) -> Result<Vec<ChangedToolInfo>, EditorsError> {
        let changed_tools: Vec<ChangedTool> =
            locked(&self.draft).changed_tools().cloned().collect();
        let mut saved = Vec::new();
        for changed in changed_tools {
            let tool_id = changed.before().tool.id();
            let now = match tools.compiled_tool(tool_id).await {
                Ok(tool) => tool,
                // Deleted since.
                Err(ToolsRuntimeError::UnknownTool(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            let merged = changed.merge_into(&now);
            if !merged.conflicts.is_empty() {
                return Err(EditorsError::ToolChangedSince(now.name().to_string()));
            }
            if changed.before().is_author {
                tools.publish_new_version(tool_id, merged.files).await?;
            } else {
                tools.create_change_request(tool_id, merged.files).await?;
            }
            saved.push(ChangedToolInfo::of(&changed));
            Arc::make_mut(&mut locked(&self.draft)).remove_changed_tool(&tool_id);
        }
        Ok(saved)
    }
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

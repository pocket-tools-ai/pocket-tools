use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tool::{
    BundleHash, Manifest, OpHash, PreferredLanguages, Tool, ToolBundle, ToolId, ToolTexts,
    VersionHash, api::ApiCall,
};
use tool_editor::{
    AnswerWithEvents, Attempt, AttemptError, Conflict, Draft, INSTRUCTIONS, Request,
    SimulatedBackend,
};
use tools_runtime::{
    BundlesToMerge, RequestWording, ToolsRuntime, ToolsRuntimeError, run_blocking,
};

use super::{
    AgentRequest, AttemptStart, CommitOutcome, EditorMode, EditorsError, ShownDraft, compiled,
    locked, tool_name,
};

/// What the draft has besides the version this device runs.
#[derive(Clone, Copy)]
pub(super) enum MergedIn {
    ChangeRequest(OpHash),
    OtherVersion(VersionHash),
}

pub(super) enum EditTarget {
    New,
    Authored,
    SomeoneElses {
        authors_version: Arc<Tool>,
    },
    Merge {
        merged_in: MergedIn,
        bundles: BundlesToMerge,
        conflicts: Mutex<Vec<Conflict>>,
    },
}

impl EditTarget {
    fn mode(&self) -> EditorMode {
        match self {
            EditTarget::New => EditorMode::Creating,
            EditTarget::Authored => EditorMode::Editing,
            EditTarget::SomeoneElses { .. } => EditorMode::Proposing,
            EditTarget::Merge {
                merged_in: MergedIn::ChangeRequest(_),
                ..
            } => EditorMode::TryingRequest,
            EditTarget::Merge {
                merged_in: MergedIn::OtherVersion(_),
                ..
            } => EditorMode::Merging,
        }
    }
}

/// With the files the backend was made for.
type RenderBackend = Option<(BundleHash, SimulatedBackend)>;

struct RunningAttempt {
    attempt: tokio::sync::Mutex<Attempt>,
    dropped: CancellationToken,
    /// Outlasts what the attempt calls the draft.
    renamed: Mutex<Option<String>>,
    render_backend: tokio::sync::Mutex<RenderBackend>,
}

pub struct Editor {
    target: EditTarget,
    draft: Mutex<Arc<Draft>>,
    running_attempt: Mutex<Option<Arc<RunningAttempt>>>,
    /// The interface's to say what it holds.
    conversation: Mutex<Option<Value>>,
    backend: tokio::sync::Mutex<SimulatedBackend>,
    preferred_languages: PreferredLanguages,
}

impl Editor {
    pub(super) fn new(
        target: EditTarget,
        draft: Draft,
        backend: SimulatedBackend,
        preferred_languages: PreferredLanguages,
    ) -> Self {
        Editor {
            target,
            draft: Mutex::new(Arc::new(draft)),
            running_attempt: Mutex::default(),
            conversation: Mutex::default(),
            backend: tokio::sync::Mutex::new(backend),
            preferred_languages,
        }
    }

    pub(super) fn mode(&self) -> EditorMode {
        self.target.mode()
    }

    fn tool_id(&self) -> ToolId {
        locked(&self.draft).tool_id()
    }

    /// `None` for a tool being created: it is not one of this device's yet.
    pub fn installed_tool_id(&self) -> Option<ToolId> {
        (!matches!(self.target, EditTarget::New)).then(|| self.tool_id())
    }

    pub fn shown_draft(&self) -> ShownDraft {
        let draft = locked(&self.draft).clone();
        let paths = |conflicts: &[Conflict]| {
            let paths = conflicts.iter().map(|conflict| conflict.path.clone());
            paths.collect()
        };
        let conflicts = match &self.target {
            EditTarget::Merge { conflicts, .. } => paths(&locked(conflicts)),
            _ => Vec::new(),
        };
        ShownDraft {
            name: draft.name_for(&self.preferred_languages),
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            broken: draft.is_broken(),
            files_hash: draft.files().hash(),
            conflicts,
        }
    }

    /// Its address names no file, so it says what it is.
    pub fn draft_icon(&self) -> Option<tool_node::ShownBlob> {
        let draft = locked(&self.draft).clone();
        let files = draft.files();
        let icon = files.name_and_icon()?.icon;
        Some(tool_node::ShownBlob {
            bytes: files.files().get(&icon)?.clone(),
            mime: Some(tool_frame::content_type_of(&icon)),
        })
    }

    pub fn draft_file(&self, path: &str) -> Option<Vec<u8>> {
        let draft = locked(&self.draft).clone();
        draft.files().ui_file(path).cloned()
    }

    pub fn draft_texts(&self, preferred: &PreferredLanguages) -> Option<ToolTexts> {
        let draft = locked(&self.draft).clone();
        draft.files().texts_for(preferred).ok()
    }

    pub async fn draft_blob(&self, blob: &tool::BlobHash) -> Option<tool_node::ShownBlob> {
        let (bytes, mime) = self.backend.lock().await.blob(blob)?;
        let mime = Some(mime);
        Some(tool_node::ShownBlob { bytes, mime })
    }

    /// Also while a request runs, which then does not undo it.
    pub async fn rename(&self, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        {
            let mut draft = locked(&self.draft);
            // Left as they see it, which may be a translation of its name.
            let shown = draft.name_for(&self.preferred_languages);
            if name == shown && shown != draft.name() {
                return Ok(name);
            }
            Arc::make_mut(&mut draft).rename(&name)?;
            if let Some(running_attempt) = locked(&self.running_attempt).as_ref() {
                *locked(&running_attempt.renamed) = Some(name.clone());
            }
        }
        // With conflicts still to resolve it may not compile: what is on show then stays as it
        // was.
        match self.run_draft().await {
            Ok(()) | Err(EditorsError::Tools(ToolsRuntimeError::Tool(_))) => Ok(name),
            Err(error) => Err(error),
        }
    }

    async fn run_draft(&self) -> Result<(), EditorsError> {
        // The backend is held from before the draft is read, so whoever is
        // last leaves it on the newest.
        let mut backend = self.backend.lock().await;
        let next = locked(&self.draft).next_version();
        backend.switch_to_version(compiled(next).await?)?;
        Ok(())
    }

    pub async fn draft_manifest(&self) -> Manifest {
        self.backend.lock().await.tool().manifest().clone()
    }

    pub async fn answer_draft(&self, call: ApiCall) -> Result<AnswerWithEvents, EditorsError> {
        Ok(self.backend.lock().await.answer(call)?)
    }

    pub async fn begin_attempt(
        &self,
        tools: &ToolsRuntime,
        asked: AgentRequest,
    ) -> Result<AttemptStart, EditorsError> {
        self.drop_attempt();
        let other_tools = tools.tools_other_than(self.tool_id()).await;
        let draft = locked(&self.draft).clone();
        let resolved;
        let request = match (&asked, &self.target) {
            (AgentRequest::Change { request }, _) => Request::Change(request),
            (AgentRequest::Question { question }, _) => Request::Question(question),
            (
                AgentRequest::Description { language },
                EditTarget::Merge {
                    merged_in: MergedIn::ChangeRequest(_),
                    bundles: BundlesToMerge { merge_base, other },
                    ..
                },
            ) => Request::Describe {
                base: merge_base,
                requested: other,
                language,
            },
            (AgentRequest::Summary { language }, EditTarget::SomeoneElses { authors_version }) => {
                Request::Summarize {
                    language,
                    authors_version: authors_version.bundle(),
                }
            }
            (AgentRequest::Summary { .. }, _) => return Err(not_of_someone_elses_tool()),
            (AgentRequest::Diagnosis { language }, _) if draft.is_broken() => {
                Request::Diagnose { language }
            }
            (AgentRequest::Diagnosis { .. }, _) => {
                return Err(EditorsError::Refused("this tool is not broken".to_string()));
            }
            (AgentRequest::Resolution, EditTarget::Merge { conflicts, .. }) => {
                resolved = std::mem::take(&mut *locked(conflicts));
                Request::Resolve(&resolved)
            }
            (AgentRequest::Description { .. } | AgentRequest::Resolution, _) => {
                return Err(not_trying_a_request());
            }
        };
        let (attempt, opening) =
            Attempt::begin(&draft, other_tools, request, tools.preferred_languages());
        let running_attempt = RunningAttempt {
            attempt: tokio::sync::Mutex::new(attempt),
            dropped: CancellationToken::new(),
            renamed: Mutex::default(),
            render_backend: tokio::sync::Mutex::default(),
        };
        *locked(&self.running_attempt) = Some(Arc::new(running_attempt));
        Ok(AttemptStart {
            instructions: instructions_for_the_model(),
            opening,
        })
    }

    fn running_attempt(&self) -> Result<Arc<RunningAttempt>, EditorsError> {
        locked(&self.running_attempt)
            .clone()
            .ok_or(EditorsError::NoAttempt)
    }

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

    /// The attempt is free meanwhile.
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
            let changed = attempt.commit(draft, renamed.as_deref())?;
            changed
        };
        if changed {
            // It passed the check, so it compiles.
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

    pub async fn rendered_texts(&self, preferred: &PreferredLanguages) -> Option<ToolTexts> {
        let running_attempt = self.running_attempt().ok()?;
        let attempt = running_attempt.attempt.lock().await;
        attempt.files().texts_for(preferred).ok()
    }

    /// The coding model sees what is rendered, so it has only what the tool's scenarios write,
    /// never the person's data.
    async fn render_backend<'a>(
        &self,
        running_attempt: &'a RunningAttempt,
    ) -> Result<tokio::sync::MutexGuard<'a, RenderBackend>, EditorsError> {
        let next = {
            let attempt = running_attempt.attempt.lock().await;
            attempt.next_version()
        };
        let hash = next.hash();
        let mut render_backend = running_attempt.render_backend.lock().await;
        if render_backend.as_ref().map(|(made_for, _)| *made_for) != Some(hash) {
            let tool = compiled(next).await?;
            let backend =
                run_blocking(move || Ok(SimulatedBackend::with_scenario_data(tool))).await??;
            *render_backend = Some((hash, backend));
        }
        Ok(render_backend)
    }

    pub async fn answer_render(&self, call: ApiCall) -> Result<AnswerWithEvents, EditorsError> {
        let running_attempt = self.running_attempt()?;
        let mut render_backend = self.render_backend(&running_attempt).await?;
        let (_, backend) = render_backend.as_mut().expect("it was just made");
        Ok(backend.answer(call)?)
    }

    /// The coding model reads the output, so it runs on what the tool's scenarios write.
    /// The one in `folder`, such as `queries/list`.
    pub async fn try_query_or_mutation(
        &self,
        folder: String,
        input: Value,
    ) -> Result<Value, EditorsError> {
        let running_attempt = self.running_attempt()?;
        let next = running_attempt.attempt.lock().await.next_version();
        let tool = compiled(next).await?;
        let trying = run_blocking(move || Ok(SimulatedBackend::try_code(tool, &folder, input)));
        Ok(trying.await??)
    }

    pub fn stored_conversation(&self) -> Option<Value> {
        locked(&self.conversation).clone()
    }

    pub fn store_conversation(&self, conversation: Option<Value>) {
        *locked(&self.conversation) = conversation;
    }

    pub async fn create_tool(&self, tools: &ToolsRuntime) -> Result<ToolId, EditorsError> {
        let EditTarget::New = &self.target else {
            return Err(not_of_a_new_tool());
        };
        let draft = self.draft_to_hand_in()?;
        Ok(tools.create_tool(draft.next_version()).await?)
    }

    pub async fn publish_new_version(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::Authored = &self.target else {
            return Err(not_of_an_authored_tool());
        };
        let draft = self.draft_to_hand_in()?;
        let files = files_on_newest_version(&draft, tools).await?;
        tools.publish_new_version(self.tool_id(), files).await?;
        Ok(())
    }

    /// Goes to the author with `title` and `summary`. The tool stays as it is on this device.
    pub async fn create_change_request(
        &self,
        tools: &ToolsRuntime,
        title: &str,
        summary: &str,
    ) -> Result<(), EditorsError> {
        let EditTarget::SomeoneElses { .. } = &self.target else {
            return Err(not_of_someone_elses_tool());
        };
        let draft = self.draft_to_hand_in()?;
        let files = files_on_newest_version(&draft, tools).await?;
        let wording = RequestWording {
            title: title.to_string(),
            summary: summary.to_string(),
        };
        tools
            .create_change_request(self.tool_id(), files, wording)
            .await?;
        Ok(())
    }

    /// As the draft has it, changed by the author or not.
    pub async fn accept_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let change_request = self.tried_request()?;
        let draft = locked(&self.draft).clone();
        let files = files_on_newest_version(&draft, tools).await?;
        tools
            .accept_change_request(self.tool_id(), change_request, files)
            .await?;
        Ok(())
    }

    /// As the draft has it: everyone moves to it, from either of the two versions.
    pub async fn publish_merge(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::Merge {
            merged_in: MergedIn::OtherVersion(other),
            ..
        } = &self.target
        else {
            return Err(not_merging_versions());
        };
        let files = locked(&self.draft).files().clone();
        tools.publish_merge(self.tool_id(), *other, files).await?;
        Ok(())
    }

    fn tried_request(&self) -> Result<OpHash, EditorsError> {
        match &self.target {
            EditTarget::Merge {
                merged_in: MergedIn::ChangeRequest(change_request),
                ..
            } => Ok(*change_request),
            _ => Err(not_trying_a_request()),
        }
    }

    pub async fn decline_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        tools
            .decline_change_request(self.tool_id(), self.tried_request()?)
            .await?;
        Ok(())
    }

    fn draft_to_hand_in(&self) -> Result<Arc<Draft>, EditorsError> {
        let draft = locked(&self.draft).clone();
        if !draft.is_changed() {
            return Err(EditorsError::Refused("nothing changed".to_string()));
        }
        Ok(draft)
    }
}

/// An author may have published a newer one while the person edited.
async fn files_on_newest_version(
    draft: &Draft,
    tools: &ToolsRuntime,
) -> Result<ToolBundle, EditorsError> {
    let tool_id = draft.tool_id();
    tools.try_to_move_to_newest_version(tool_id).await;
    let newest = tools.tool_to_edit(tool_id).await?.tool;
    Ok(draft.merge_onto_current_version(&newest))
}

fn not_of_a_new_tool() -> EditorsError {
    EditorsError::Refused("this editor is of a tool that exists already".to_string())
}

fn not_of_an_authored_tool() -> EditorsError {
    EditorsError::Refused("this editor is not of a tool the person made".to_string())
}

fn not_of_someone_elses_tool() -> EditorsError {
    EditorsError::Refused("this editor is not of someone else's tool".to_string())
}

fn not_merging_versions() -> EditorsError {
    EditorsError::Refused("this editor is not merging two versions".to_string())
}

fn not_trying_a_request() -> EditorsError {
    EditorsError::Refused("this editor is not trying a change request".to_string())
}

#[cfg(not(feature = "e2e-tests"))]
fn instructions_for_the_model() -> String {
    INSTRUCTIONS.to_string()
}

/// The end-to-end tests run side by side against one scripted model, which
/// tells by this whose test a call is (supabase/tests/scripted-model).
#[cfg(feature = "e2e-tests")]
fn instructions_for_the_model() -> String {
    match std::env::var("CODING_MODEL_SCRIPT") {
        Ok(script) => format!("{INSTRUCTIONS}\n\nScript: {script}"),
        Err(_) => INSTRUCTIONS.to_string(),
    }
}

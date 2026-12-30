use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tool::{BundleHash, Manifest, OpHash, Tool, ToolId, api::ApiCall};
use tool_editor::{
    AnswerWithEvents, Attempt, AttemptError, Conflict, Draft, INSTRUCTIONS, Request,
    SimulatedBackend,
};
use tools_runtime::{
    ChangeRequestBundles, CustomizationToMerge, KeptBundle, RequestWording, ToolsRuntime,
    ToolsRuntimeError, run_blocking,
};

use super::{
    AgentRequest, AttemptStart, CommitOutcome, EditorMode, EditorsError, ShownDraft, compiled,
    locked, tool_name,
};

pub(super) struct TriedRequest {
    pub(super) hash: OpHash,
    pub(super) bundles: ChangeRequestBundles,
}

pub(super) enum EditTarget {
    New,
    Authored,
    SomeoneElses {
        /// What a customization or a change request is made on, whether the draft
        /// began from a customization or not.
        authors_version: Arc<Tool>,
        /// What the draft began from. Only an edit of the customization has
        /// what it proposed in it.
        edited_from: BundleHash,
        /// The tool may move to a newer version while the person edits.
        _authors_version_kept: KeptBundle,
        replaces_customization_from_another_device: bool,
    },
    MergingCustomization {
        merging: Box<CustomizationToMerge>,
        _authors_version_kept: KeptBundle,
        /// The coding agent changed the draft, and it passed the check, so the
        /// conflicts are resolved: by the merge asked for as the editor opened,
        /// or by what the person asked for after it failed or was stopped.
        is_merged: AtomicBool,
    },
    ChangeRequest {
        tried: TriedRequest,
        conflicts: Mutex<Vec<Conflict>>,
    },
}

impl EditTarget {
    fn mode(&self) -> EditorMode {
        match self {
            EditTarget::New => EditorMode::Creating,
            EditTarget::Authored => EditorMode::Editing,
            EditTarget::SomeoneElses { .. } => EditorMode::Customizing,
            EditTarget::MergingCustomization { .. } => EditorMode::MergingCustomization,
            EditTarget::ChangeRequest { .. } => EditorMode::TryingRequest,
        }
    }

    fn authors_version(&self) -> Option<&Arc<Tool>> {
        match self {
            EditTarget::SomeoneElses {
                authors_version, ..
            } => Some(authors_version),
            EditTarget::MergingCustomization { merging, .. } => Some(&merging.authors_version),
            _ => None,
        }
    }

    fn edited_from(&self) -> Option<BundleHash> {
        match self {
            EditTarget::SomeoneElses { edited_from, .. } => Some(*edited_from),
            EditTarget::MergingCustomization { merging, .. } => Some(merging.customization_bundle),
            _ => None,
        }
    }
}

/// With the files the backend was made for.
type RenderBackend = Option<(BundleHash, SimulatedBackend)>;

struct RunningAttempt {
    attempt: tokio::sync::Mutex<Attempt>,
    dropped: CancellationToken,
    commit_counts_as_merge: bool,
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
            EditTarget::ChangeRequest { conflicts, .. } => paths(&locked(conflicts)),
            EditTarget::MergingCustomization {
                merging, is_merged, ..
            } if !is_merged.load(Ordering::SeqCst) => paths(&merging.merged.conflicts),
            _ => Vec::new(),
        };
        ShownDraft {
            name: draft.name(),
            changed: draft.is_changed(),
            blank: draft.is_blank(),
            files_hash: draft.files().hash(),
            conflicts,
            changes_rules: draft.changes_rules(),
            customization_is_merged: self.is_customization_merged(),
            merged_customization_has_waiting_proposals: matches!(
                &self.target,
                EditTarget::MergingCustomization { merging, .. } if merging.has_waiting_proposals
            ),
            replaces_customization_from_another_device: matches!(
                self.target,
                EditTarget::SomeoneElses {
                    replaces_customization_from_another_device: true,
                    ..
                }
            ),
        }
    }

    /// Its address names no file, so it says what it is.
    pub fn draft_icon(&self) -> Option<tool_node::ShownBlob> {
        let draft = locked(&self.draft).clone();
        let files = draft.files();
        let icon = files.manifest().ok()?.icon;
        Some(tool_node::ShownBlob {
            bytes: files.files().get(&icon)?.clone(),
            mime: Some(tool_frame::content_type_of(&icon)),
        })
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

    /// Also while a request runs, which then does not undo it.
    pub async fn rename(&self, name: &str) -> Result<String, EditorsError> {
        let name = tool_name(name)?;
        {
            let mut draft = locked(&self.draft);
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
            (AgentRequest::Description { language }, EditTarget::ChangeRequest { tried, .. }) => {
                let ChangeRequestBundles {
                    merge_base,
                    requested,
                } = &tried.bundles;
                Request::Describe {
                    base: merge_base,
                    requested,
                    language,
                }
            }
            (AgentRequest::Summary { language }, target) => match target.authors_version() {
                Some(authors_version) => Request::Summarize {
                    language,
                    authors_version: authors_version.bundle(),
                },
                None => return Err(not_of_someone_elses_tool()),
            },
            (AgentRequest::Resolution, EditTarget::ChangeRequest { conflicts, .. }) => {
                resolved = std::mem::take(&mut *locked(conflicts));
                Request::Resolve(&resolved)
            }
            (
                AgentRequest::CustomizationMerge { language },
                EditTarget::MergingCustomization { merging, .. },
            ) => Request::MergeCustomization {
                made_on: &merging.merge_base,
                authors_version: merging.authors_version.bundle(),
                conflicts: &merging.merged.conflicts,
                language,
            },
            (AgentRequest::Description { .. } | AgentRequest::Resolution, _) => {
                return Err(not_trying_a_request());
            }
            (AgentRequest::CustomizationMerge { .. }, _) => {
                return Err(EditorsError::Refused(
                    "this editor has no customization to merge".to_string(),
                ));
            }
        };
        let commit_counts_as_merge = matches!(
            asked,
            AgentRequest::CustomizationMerge { .. } | AgentRequest::Change { .. }
        );
        let (mut attempt, opening) = Attempt::begin(&draft, other_tools, request);
        // Until then the draft has the author's side of each conflict, and may not
        // work with the rest.
        if matches!(self.target, EditTarget::MergingCustomization { .. })
            && !self.is_customization_merged()
        {
            attempt.require_check();
        }
        let running_attempt = RunningAttempt {
            attempt: tokio::sync::Mutex::new(attempt),
            dropped: CancellationToken::new(),
            commit_counts_as_merge,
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
            if let EditTarget::MergingCustomization { is_merged, .. } = &self.target
                && running_attempt.commit_counts_as_merge
                && !attempt.is_unchecked()
            {
                is_merged.store(true, Ordering::SeqCst);
            }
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
    pub async fn try_function(
        &self,
        function_name: &str,
        input: Value,
    ) -> Result<Value, EditorsError> {
        let running_attempt = self.running_attempt()?;
        let next = running_attempt.attempt.lock().await.next_version();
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
        let files = draft.merge_onto_current_version(&*tools.compiled_tool(self.tool_id()).await?);
        tools.publish_new_version(self.tool_id(), files).await?;
        Ok(())
    }

    /// A change request to the author, made on their version, that goes with
    /// `title` and `summary`. Unless the rules change, it is the person's
    /// customization at once too. With other rules nothing runs: a customization
    /// being merged then gives way to the author's version.
    pub async fn create_change_request(
        &self,
        tools: &ToolsRuntime,
        title: &str,
        summary: &str,
    ) -> Result<(), EditorsError> {
        let (Some(authors_version), Some(edited_from)) =
            (self.target.authors_version(), self.target.edited_from())
        else {
            return Err(not_of_someone_elses_tool());
        };
        let draft = self.draft_to_hand_in()?;
        let tool_id = self.tool_id();
        if !draft.is_changed() {
            return self
                .drop_customization_merged_into_authors_version(tools)
                .await;
        }
        // Merged onto what runs now, before the customization changes that.
        let proposed = draft.merge_onto_current_version(&*tools.compiled_tool(tool_id).await?);
        let wording = RequestWording {
            title: title.to_string(),
            summary: summary.to_string(),
        };
        let changes_rules = draft.changes_rules();
        match &self.target {
            EditTarget::MergingCustomization { .. } if changes_rules => {
                let proposing =
                    tools.propose_and_remove_customization(tool_id, proposed, wording, edited_from);
                proposing.await?;
            }
            _ if changes_rules => {
                tools
                    .create_change_request(tool_id, proposed, wording, edited_from)
                    .await?;
            }
            _ => {
                let customized = draft.files().clone();
                let made_on = authors_version.bundle().hash();
                let proposing = tools.customize_and_propose(
                    tool_id,
                    customized,
                    made_on,
                    edited_from,
                    proposed,
                    wording,
                );
                proposing.await?;
            }
        }
        Ok(())
    }

    /// Nothing goes to the author.
    pub async fn customize(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let (Some(authors_version), Some(edited_from)) =
            (self.target.authors_version(), self.target.edited_from())
        else {
            return Err(not_of_someone_elses_tool());
        };
        let draft = self.draft_to_hand_in()?;
        if !draft.is_changed() {
            return self
                .drop_customization_merged_into_authors_version(tools)
                .await;
        }
        let made_on = authors_version.bundle().hash();
        let customizing =
            tools.customize(self.tool_id(), draft.files().clone(), made_on, edited_from);
        customizing.await?;
        Ok(())
    }

    /// Only a customization being merged is handed in unchanged: merged into just
    /// the author's version, which then has all of it, and all it proposed.
    async fn drop_customization_merged_into_authors_version(
        &self,
        tools: &ToolsRuntime,
    ) -> Result<(), EditorsError> {
        let removing = tools.remove_customization_withdrawing_its_proposals(self.tool_id());
        Ok(removing.await?)
    }

    fn is_customization_merged(&self) -> bool {
        match &self.target {
            EditTarget::MergingCustomization { is_merged, .. } => is_merged.load(Ordering::SeqCst),
            _ => false,
        }
    }

    /// As the draft has it, changed by the author or not.
    pub async fn accept_change_request(&self, tools: &ToolsRuntime) -> Result<(), EditorsError> {
        let EditTarget::ChangeRequest { tried, .. } = &self.target else {
            return Err(not_trying_a_request());
        };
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

    /// A customization being merged is handed in also when it merged into just the
    /// author's version: then it is no customization any more.
    fn draft_to_hand_in(&self) -> Result<Arc<Draft>, EditorsError> {
        let draft = locked(&self.draft).clone();
        match &self.target {
            EditTarget::MergingCustomization { .. } if !self.is_customization_merged() => {
                Err(EditorsError::Refused(
                    "the coding agent has not merged the customization yet".to_string(),
                ))
            }
            EditTarget::MergingCustomization { .. } => Ok(draft),
            _ if !draft.is_changed() => Err(EditorsError::Refused("nothing changed".to_string())),
            _ => Ok(draft),
        }
    }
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

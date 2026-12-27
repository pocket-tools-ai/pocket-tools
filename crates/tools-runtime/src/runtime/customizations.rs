//! A person's changes to someone else's tool run at once, and only on their
//! devices. A customization is a whole bundle with the author's genesis and
//! rules, so the tool stays in its network and on everyone's data. Each newer
//! version of the author's takes it along where they changed other files;
//! where they changed the same, or the rules, the author's version runs until
//! the person merges the two.

use std::{collections::HashMap, sync::Arc};

use serde::Serialize;
use tool::{BundleHash, OpHash, Tool, ToolBundle, ToolId};
use tool_editor::Merged;
use tool_node::TempTag;
use tool_store::{MAX_BLOB_BYTES, RequestState};

use super::{ToolsRuntime, ToolsRuntimeError, locked, run_blocking};
use crate::personal_space::{Customization, PersonalOp, PersonalSpaceContents, ToolRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CustomizationState {
    Applied,
    /// The author changed the same files since, or the rules: their version runs
    /// until the person merges the two.
    Diverged,
}

pub struct CustomizationToMerge {
    pub authors_version: Arc<Tool>,
    /// What both changed from: the author's version it was made on, or the newest
    /// proposal of it the author accepted.
    pub merge_base: ToolBundle,
    /// The author's version with all of the customization that touches no file
    /// the author changed too.
    pub merged: Merged,
    pub customization_bundle: BundleHash,
    /// Saving the merge then proposes it too, in their place.
    pub has_waiting_proposals: bool,
}

/// The bundle stays on this device for as long as this is held, whatever the
/// tool moves to meanwhile.
pub struct KeptBundle {
    _tag: TempTag,
}

pub(super) struct PreparedCustomization {
    pub authors_version: Arc<Tool>,
    /// None when it is the author's version again.
    pub customization: Option<Customization>,
    /// Keeps its bundle until the personal space names it.
    pub kept: TempTag,
}

enum CustomizationOnNewerVersion {
    AuthorHasItAll,
    Merged(Arc<Tool>),
    /// Or it can't be merged on this device, which lacks its bundles.
    Diverged,
}

impl ToolsRuntime {
    pub(super) fn customization(&self, tool_id: ToolId) -> Option<Customization> {
        let personal = self.personal_space.contents();
        let customization = personal.borrow().customizations.get(&tool_id).cloned();
        customization
    }

    /// Made on another of the person's devices, which keeps its bundle: here the
    /// author's version runs, and saving an edit replaces it.
    pub async fn has_customization_from_another_device(&self, tool_id: ToolId) -> bool {
        match self.customization(tool_id) {
            Some(customization) => !self.blobs.has(customization.bundle).await,
            None => false,
        }
    }

    /// None also where this device lacks its bundles, which another of the
    /// person's devices made: nothing of it runs here.
    pub(super) async fn customization_state(
        &self,
        record: &ToolRecord,
    ) -> Option<CustomizationState> {
        let customization = self.customization(record.tool_id)?;
        if !self.blobs.has(customization.bundle).await {
            return None;
        }
        if customization.made_on == record.bundle_hash {
            return Some(CustomizationState::Applied);
        }
        self.blobs
            .has(customization.made_on)
            .await
            .then_some(CustomizationState::Diverged)
    }

    pub(super) async fn running_bundle(&self, record: &ToolRecord) -> BundleHash {
        match self.customization(record.tool_id) {
            Some(customization)
                if self.customization_state(record).await == Some(CustomizationState::Applied) =>
            {
                customization.bundle
            }
            _ => record.bundle_hash,
        }
    }

    /// `files` were made on the author's version `made_on`, as an edit of
    /// `edited_from`. If the tool moved to a newer one since, they are brought
    /// onto it. Changing the rules is refused: those are everyone's, and can
    /// only be proposed to the author.
    pub async fn customize(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        made_on: BundleHash,
        edited_from: BundleHash,
    ) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let PreparedCustomization {
            authors_version,
            customization,
            kept: _kept,
        } = self
            .prepare_customization(tool_id, files, made_on, edited_from)
            .await?;
        self.bring_onto_and_record(authors_version, customization)
            .await?;
        self.reopen_if_open(tool_id).await
    }

    /// Checked and stored, but not recorded yet. The caller holds `changing`.
    pub(super) async fn prepare_customization(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        made_on: BundleHash,
        edited_from: BundleHash,
    ) -> Result<PreparedCustomization, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        let made_on_tool = self.compiled_bundle(made_on).await?;
        if self.is_author(&made_on_tool)? {
            return Err(ToolsRuntimeError::Refused(
                "what the tool's author changes is a new version for everyone".to_string(),
            ));
        }
        let customized = version_after(&made_on_tool, files).await?;
        let rules = customized.rules_hash();
        if rules != made_on_tool.rules_hash() {
            return Err(ToolsRuntimeError::Refused(
                "the rules are the same for everyone: a change to them can only be proposed to the tool's author"
                    .to_string(),
            ));
        }
        let (bundle, kept) = self.blobs.put_bundle(customized.bundle()).await?;
        // Changed back to the author's version, it is no customization.
        let customization = (bundle != made_on).then_some(Customization {
            bundle,
            made_on,
            rules,
            proposals: self.proposals_in_an_edit_of(tool_id, edited_from),
        });
        let authors_version = if record.bundle_hash == made_on {
            made_on_tool
        } else {
            self.compiled_bundle(record.bundle_hash).await?
        };
        Ok(PreparedCustomization {
            authors_version,
            customization,
            kept,
        })
    }

    /// What it proposed stays with the author.
    pub async fn remove_customization(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        self.remove_customization_with_changing_locked(tool_id)
            .await
    }

    /// For when the author's version has all of it, and so all it proposed.
    pub async fn remove_customization_withdrawing_its_proposals(
        &self,
        tool_id: ToolId,
    ) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        if let Some(customization) = self.customization(tool_id) {
            let running = self.compiled_tool(tool_id).await?;
            let withdrawing = self.change_versions(running, async |node| {
                withdraw_waiting(node, &customization.proposals).await
            });
            withdrawing.await?;
        }
        self.remove_customization_with_changing_locked(tool_id)
            .await
    }

    pub(super) async fn remove_customization_with_changing_locked(
        &self,
        tool_id: ToolId,
    ) -> Result<(), ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        let authors_version = self.compiled_bundle(record.bundle_hash).await?;
        self.record_tool_and_customization(authors_version, None)
            .await?;
        self.reopen_if_open(tool_id).await
    }

    /// Another of the person's devices may have moved the tool to a newer version
    /// of its author's before it brought the customization along: this one
    /// does it then. Only what can't be merged by itself stays diverged.
    pub async fn bring_customization_along(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<CustomizationState>, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        self.bring_customization_along_with_changing_locked(tool_id)
            .await?;
        let record = self.tool_record(tool_id)?;
        Ok(self.customization_state(&record).await)
    }

    pub(super) async fn bring_customization_along_with_changing_locked(
        &self,
        tool_id: ToolId,
    ) -> Result<(), ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        if self.customization_state(&record).await != Some(CustomizationState::Diverged) {
            return Ok(());
        }
        let authors_version = self.compiled_bundle(record.bundle_hash).await?;
        self.set_installed_version(authors_version).await?;
        self.reopen_if_open(tool_id).await
    }

    /// None unless it diverged, also after bringing it along.
    pub async fn customization_to_merge(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<CustomizationToMerge>, ToolsRuntimeError> {
        if self.bring_customization_along(tool_id).await? != Some(CustomizationState::Diverged) {
            return Ok(None);
        }
        let record = self.tool_record(tool_id)?;
        let Some(customization) = self.customization(tool_id) else {
            return Ok(None);
        };
        let authors_version = self.compiled_bundle(record.bundle_hash).await?;
        let merge_base = self.merge_base_of(tool_id, &customization).await;
        let merge_base = self.read_bundle(merge_base).await?;
        let customized = self.read_bundle(customization.bundle).await?;
        let merged = tool_editor::merge(&merge_base, authors_version.bundle(), &customized);
        let waiting = self.still_waiting(tool_id, &customization.proposals);
        Ok(Some(CustomizationToMerge {
            authors_version,
            merge_base,
            merged,
            customization_bundle: customization.bundle,
            has_waiting_proposals: !waiting.is_empty(),
        }))
    }

    /// Never the customization, even while the compiled tool kept is.
    pub async fn compiled_authors_version(
        &self,
        tool_id: ToolId,
    ) -> Result<Arc<Tool>, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        let kept = locked(&self.compiled).get(&tool_id).cloned();
        match kept {
            Some(tool) if tool.bundle().hash() == record.bundle_hash => Ok(tool),
            _ => self.compiled_bundle(record.bundle_hash).await,
        }
    }

    pub async fn keep_bundle_while_held(
        &self,
        tool: &Tool,
    ) -> Result<KeptBundle, ToolsRuntimeError> {
        let (_, tag) = self.blobs.put_bundle(tool.bundle()).await?;
        Ok(KeptBundle { _tag: tag })
    }

    /// Has the tool on the author's version `authors_version`, with `customization`
    /// brought onto it where it can be. The caller holds `changing`.
    pub(super) async fn bring_onto_and_record(
        &self,
        authors_version: Arc<Tool>,
        customization: Option<Customization>,
    ) -> Result<(), ToolsRuntimeError> {
        let tool_id = authors_version.id();
        let newest = authors_version.bundle().hash();
        let (customization, _kept) = match customization {
            Some(customization) if customization.made_on != newest => {
                let merge_base = self.merge_base_of(tool_id, &customization).await;
                let on_newer = Box::pin(self.customization_brought_onto(
                    &customization,
                    merge_base,
                    &authors_version,
                ));
                match on_newer.await {
                    CustomizationOnNewerVersion::AuthorHasItAll => (None, None),
                    CustomizationOnNewerVersion::Diverged => (Some(customization), None),
                    CustomizationOnNewerVersion::Merged(merged) => {
                        let (bundle, kept) = self.blobs.put_bundle(merged.bundle()).await?;
                        let customization = Customization {
                            bundle,
                            made_on: newest,
                            rules: merged.rules_hash(),
                            proposals: self.still_waiting(tool_id, &customization.proposals),
                        };
                        (Some(customization), Some(kept))
                    }
                }
            }
            // Merged in the editor onto the newest, its answered proposals go as
            // they would brought along by itself. On the `made_on` it had they
            // stay: this device may know one was accepted before its record moves
            // to the version that has it, and that one is the base it is brought
            // onto it from.
            Some(customization) => {
                let made_on_before = self.customization(tool_id).map(|it| it.made_on);
                let moved = made_on_before.is_some_and(|before| before != customization.made_on);
                let proposals = match moved {
                    true => self.still_waiting(tool_id, &customization.proposals),
                    false => customization.proposals,
                };
                let customization = Customization {
                    proposals,
                    ..customization
                };
                (Some(customization), None)
            }
            None => (None, None),
        };
        // Boxed: it is a large future, and every change to a tool waits on it.
        Box::pin(self.record_tool_and_customization(authors_version, customization)).await
    }

    /// Those of the customization `edited_from` is, which an edit of it has in it.
    /// An edit begun from the author's version, as on a device that lacks the
    /// customization's bundle, has none of them.
    pub(super) fn proposals_in_an_edit_of(
        &self,
        tool_id: ToolId,
        edited_from: BundleHash,
    ) -> Vec<OpHash> {
        match self.customization(tool_id) {
            Some(customization) if customization.bundle == edited_from => customization.proposals,
            _ => Vec::new(),
        }
    }

    /// Kept while held, to record it again.
    pub(super) async fn keep_bundles_of(
        &self,
        customization: Option<&Customization>,
    ) -> Result<Vec<TempTag>, ToolsRuntimeError> {
        let mut kept = Vec::new();
        for bundle in customization.iter().flat_map(|it| [it.bundle, it.made_on]) {
            // From another of the person's devices, it was never here.
            if let Some(files) = self.blobs.read_bundle(bundle).await? {
                kept.push(self.blobs.put_bundle(&files).await?.1);
            }
        }
        Ok(kept)
    }

    /// Once the author accepted a proposal of it, maybe changed, only what the
    /// person changed since is theirs. From `made_on`, the author's changes to the
    /// proposal would look like changes to the same files. Only one `made_on`
    /// doesn't have yet is still in `proposals`: the answered ones are left out
    /// once the customization is recorded on a newer `made_on`.
    async fn merge_base_of(&self, tool_id: ToolId, customization: &Customization) -> BundleHash {
        let known = self.known_versions.borrow().get(&tool_id).cloned();
        let newest_accepted = known.and_then(|known| {
            let proposals = customization.proposals.iter().rev();
            let mut requests = proposals.filter_map(|hash| known.change_request(*hash).cloned());
            requests.find(|request| request.state == RequestState::Accepted)
        });
        match newest_accepted {
            Some(request) if self.blobs.has(request.version.bundle).await => request.version.bundle,
            _ => customization.made_on,
        }
    }

    /// Those this device doesn't know to be answered.
    pub(super) fn still_waiting(&self, tool_id: ToolId, proposals: &[OpHash]) -> Vec<OpHash> {
        let all_known = self.known_versions.borrow();
        let known = all_known.get(&tool_id);
        let is_waiting = |hash: &&OpHash| {
            let request = known.and_then(|known| known.change_request(**hash));
            request.is_none_or(|request| request.state == RequestState::Waiting)
        };
        proposals.iter().filter(is_waiting).copied().collect()
    }

    async fn customization_brought_onto(
        &self,
        customization: &Customization,
        merge_base: BundleHash,
        authors_version: &Tool,
    ) -> CustomizationOnNewerVersion {
        let read = async |bundle| self.blobs.read_bundle(bundle).await.ok().flatten();
        let (Some(merge_base), Some(customized)) =
            (read(merge_base).await, read(customization.bundle).await)
        else {
            return CustomizationOnNewerVersion::Diverged;
        };
        let newest = authors_version.bundle();
        let merged = tool_editor::merge(&merge_base, newest, &customized);
        if !merged.conflicts.is_empty() {
            return CustomizationOnNewerVersion::Diverged;
        }
        let next = merged.files.as_version_after(authors_version);
        if next.hash() == newest.hash() {
            return CustomizationOnNewerVersion::AuthorHasItAll;
        }
        // Under other rules it could misread what is written, or write what is
        // refused.
        if customization.rules != authors_version.rules_hash() {
            return CustomizationOnNewerVersion::Diverged;
        }
        // Changes to different files can still not work together.
        match compiled(next).await {
            Ok(merged) => CustomizationOnNewerVersion::Merged(merged),
            Err(_) => CustomizationOnNewerVersion::Diverged,
        }
    }

    /// Records the tool on `authors_version`, run with `customization` if it
    /// applies. The caller holds `changing`, and what keeps the bundles until now.
    pub(super) async fn record_tool_and_customization(
        &self,
        authors_version: Arc<Tool>,
        customization: Option<Customization>,
    ) -> Result<(), ToolsRuntimeError> {
        let tool_id = authors_version.id();
        let record = ToolRecord {
            tool_id,
            bundle_hash: authors_version.bundle().hash(),
        };
        let record_before = self.find_tool_record(tool_id);
        let customization_before = self.customization(tool_id);
        // What it was made on is needed to bring it onto the next version.
        let bundles_to_keep =
            |record: Option<&ToolRecord>, customization: &Option<Customization>| {
                let customization = customization.iter();
                let customization = customization.flat_map(|it| [it.bundle, it.made_on]);
                let authors = record.map(|record| record.bundle_hash);
                customization.chain(authors).collect::<Vec<_>>()
            };
        let next = bundles_to_keep(Some(&record), &customization);
        // The personal space must never name a bundle the device could lose: the
        // new ones are kept before it does, and the old let go after.
        let mut kept_while_publishing = next.clone();
        kept_while_publishing.extend(bundles_to_keep(
            record_before.as_ref(),
            &customization_before,
        ));
        self.blobs
            .keep_running_bundles(tool_id, &kept_while_publishing)
            .await?;
        self.blobs.flush_to_disk().await?;
        // The record first: stopped in between, the customization is left behind
        // it, to be brought along, never ahead of it, where it would be brought
        // back onto an older version.
        if record_before.as_ref() != Some(&record) {
            let installed = PersonalOp::ToolInstalled(record.clone());
            self.personal_space.publish(installed).await?;
        }
        if customization_before != customization {
            self.personal_space
                .publish(match customization.clone() {
                    Some(customization) => PersonalOp::Customized {
                        tool_id,
                        customization,
                    },
                    None => PersonalOp::CustomizationRemoved { tool_id },
                })
                .await?;
        }
        if self.running_bundle(&record).await == record.bundle_hash {
            locked(&self.compiled).insert(tool_id, authors_version);
        } else {
            locked(&self.compiled).remove(&tool_id);
        }
        self.blobs.keep_running_bundles(tool_id, &next).await?;
        Ok(())
    }

    /// Another of the person's devices may change a tool's record or
    /// customization: what this one runs follows.
    pub(super) fn follow_personal_space(&self) -> tokio::task::JoinHandle<()> {
        let tools = self.clone();
        let mut personal = self.personal_space.contents();
        tokio::spawn(async move {
            let mut before = what_each_tool_runs(&personal.borrow_and_update());
            while personal.changed().await.is_ok() {
                let now = what_each_tool_runs(&personal.borrow_and_update());
                let changed: Vec<ToolId> = now
                    .iter()
                    .filter(|(tool_id, runs)| before.get(*tool_id) != Some(*runs))
                    .map(|(tool_id, _)| *tool_id)
                    .collect();
                before = now;
                for tool_id in changed {
                    tools.bring_along_after_record_moved(tool_id).await;
                }
            }
        })
    }

    async fn bring_along_after_record_moved(&self, tool_id: ToolId) {
        let _changing = self.changing.lock().await;
        // Removed meanwhile.
        if self.find_tool_record(tool_id).is_none() {
            return;
        }
        let brought_along = self
            .bring_customization_along_with_changing_locked(tool_id)
            .await;
        if let Err(error) = brought_along {
            log::warn!("The customization of {tool_id} could not be brought along: {error}");
        }
        let Ok(record) = self.tool_record(tool_id) else {
            return;
        };
        let running = self.running_bundle(&record).await;
        let compiled = locked(&self.compiled)
            .get(&tool_id)
            .map(|tool| tool.bundle().hash());
        if compiled.is_some_and(|compiled| compiled != running) {
            locked(&self.compiled).remove(&tool_id);
            if let Err(error) = self.reopen_if_open(tool_id).await {
                log::warn!("{tool_id} could not open again on what it runs now: {error}");
            }
        }
    }

    pub(super) async fn compiled_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<Arc<Tool>, ToolsRuntimeError> {
        compiled(self.read_bundle(bundle).await?).await
    }

    pub(super) async fn read_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<ToolBundle, ToolsRuntimeError> {
        self.blobs
            .read_bundle(bundle)
            .await?
            .ok_or(ToolsRuntimeError::NoBundle)
    }
}

fn what_each_tool_runs(
    personal: &PersonalSpaceContents,
) -> HashMap<ToolId, (BundleHash, Option<Customization>)> {
    let runs = |record: &ToolRecord| {
        let customization = personal.customizations.get(&record.tool_id).cloned();
        (record.tool_id, (record.bundle_hash, customization))
    };
    personal.tools.iter().map(runs).collect()
}

pub(super) async fn withdraw_waiting(
    node: &tool_node::ToolNode,
    proposals: &[OpHash],
) -> Result<(), tool_node::ToolNodeError> {
    let versions = node.versions();
    let waiting = versions
        .list_change_requests()?
        .into_iter()
        .filter(|request| {
            proposals.contains(&request.hash) && request.state == RequestState::Waiting
        });
    for request in waiting {
        versions.withdraw_change_request(request.hash).await?;
    }
    Ok(())
}

async fn compiled(files: ToolBundle) -> Result<Arc<Tool>, ToolsRuntimeError> {
    Ok(Arc::new(run_blocking(move || Ok(files.compile()?)).await?))
}

async fn version_after(previous: &Tool, files: ToolBundle) -> Result<Arc<Tool>, ToolsRuntimeError> {
    let next = files.as_version_after(previous);
    let too_large = |contents: &Vec<u8>| contents.len() as u64 > MAX_BLOB_BYTES;
    if let Some((path, _)) = next
        .files()
        .iter()
        .find(|(_, contents)| too_large(contents))
    {
        return Err(ToolsRuntimeError::Refused(format!(
            "{path} is larger than {MAX_BLOB_BYTES} bytes"
        )));
    }
    compiled(next).await
}

#[cfg(test)]
mod tests;

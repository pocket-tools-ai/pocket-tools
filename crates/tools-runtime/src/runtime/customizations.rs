//! A person's changes to someone else's tool run at once, and only on their
//! devices. A customization is a whole bundle with the author's genesis and
//! rules, so the tool stays in its network and on everyone's data. Each newer
//! version of the author's takes it along where they changed other files;
//! where they changed the same, or the rules, the author's version runs until
//! the person merges the two.

use std::sync::Arc;

use serde::Serialize;
use tool::{BundleHash, Tool, ToolBundle, ToolId};
use tool_editor::Merged;
use tool_store::MAX_BLOB_BYTES;

use super::{ToolsRuntime, ToolsRuntimeError, locked, run_blocking};
use crate::personal_space::{Customization, PersonalOp, ToolRecord};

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
    pub made_on: ToolBundle,
    /// The author's version with all of the customization that touches no file
    /// the author changed too.
    pub merged: Merged,
}

enum OnNewerVersion {
    AlreadyInIt,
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

    /// `files` were made on the author's version `made_on`. If the tool moved to
    /// a newer one since, they are brought onto it. Changing the rules is
    /// refused: those are everyone's, and can only be proposed to the author.
    pub async fn customize(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        made_on: BundleHash,
    ) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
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
        let (bundle, _kept) = self.blobs.put_bundle(customized.bundle()).await?;
        // Changed back to the author's version, it is no customization.
        let customization = (bundle != made_on).then_some(Customization {
            bundle,
            made_on,
            rules,
        });
        let authors_version = if record.bundle_hash == made_on {
            made_on_tool
        } else {
            self.compiled_bundle(record.bundle_hash).await?
        };
        self.settle_onto(authors_version, customization).await?;
        self.reopen_if_open(tool_id).await
    }

    pub async fn remove_customization(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.tool_record(tool_id)?;
        let authors_version = self.compiled_bundle(record.bundle_hash).await?;
        self.settle(authors_version, None).await?;
        self.reopen_if_open(tool_id).await
    }

    /// None unless it diverged.
    pub async fn customization_to_merge(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<CustomizationToMerge>, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        if self.customization_state(&record).await != Some(CustomizationState::Diverged) {
            return Ok(None);
        }
        let Some(customization) = self.customization(tool_id) else {
            return Ok(None);
        };
        let authors_version = self.compiled_bundle(record.bundle_hash).await?;
        let made_on = self.read_bundle(customization.made_on).await?;
        let customized = self.read_bundle(customization.bundle).await?;
        let merged = tool_editor::merge(&made_on, authors_version.bundle(), &customized);
        Ok(Some(CustomizationToMerge {
            authors_version,
            made_on,
            merged,
        }))
    }

    pub async fn compiled_authors_version(
        &self,
        tool_id: ToolId,
    ) -> Result<Arc<Tool>, ToolsRuntimeError> {
        let record = self.tool_record(tool_id)?;
        if self.running_bundle(&record).await == record.bundle_hash {
            return self.compiled_tool(tool_id).await;
        }
        self.compiled_bundle(record.bundle_hash).await
    }

    /// Has the tool on the author's version `authors_version`, with `customization`
    /// brought onto it where it can be. The caller holds `changing`.
    pub(super) async fn settle_onto(
        &self,
        authors_version: Arc<Tool>,
        customization: Option<Customization>,
    ) -> Result<(), ToolsRuntimeError> {
        let newest = authors_version.bundle().hash();
        let (customization, _kept) = match customization {
            Some(customization) if customization.made_on != newest => {
                let on_newer = Box::pin(self.on_newer_version(&customization, &authors_version));
                match on_newer.await {
                    OnNewerVersion::AlreadyInIt => (None, None),
                    OnNewerVersion::Diverged => (Some(customization), None),
                    OnNewerVersion::Merged(merged) => {
                        let (bundle, kept) = self.blobs.put_bundle(merged.bundle()).await?;
                        let customization = Customization {
                            bundle,
                            made_on: newest,
                            rules: merged.rules_hash(),
                        };
                        (Some(customization), Some(kept))
                    }
                }
            }
            unchanged => (unchanged, None),
        };
        // Boxed: it is a large future, and every change to a tool waits on it.
        Box::pin(self.settle(authors_version, customization)).await
    }

    async fn on_newer_version(
        &self,
        customization: &Customization,
        authors_version: &Tool,
    ) -> OnNewerVersion {
        let read = async |bundle| self.blobs.read_bundle(bundle).await.ok().flatten();
        let (Some(made_on), Some(customized)) = (
            read(customization.made_on).await,
            read(customization.bundle).await,
        ) else {
            return OnNewerVersion::Diverged;
        };
        let newest = authors_version.bundle();
        let merged = tool_editor::merge(&made_on, newest, &customized);
        if !merged.conflicts.is_empty() {
            return OnNewerVersion::Diverged;
        }
        let next = merged.files.as_version_after(authors_version);
        if next.hash() == newest.hash() {
            return OnNewerVersion::AlreadyInIt;
        }
        // Under other rules it could misread what is written, or write what is
        // refused.
        if customization.rules != authors_version.rules_hash() {
            return OnNewerVersion::Diverged;
        }
        // Changes to different files can still not work together.
        match compiled(next).await {
            Ok(merged) => OnNewerVersion::Merged(merged),
            Err(_) => OnNewerVersion::Diverged,
        }
    }

    /// Records the tool on `authors_version`, run with `customization` if it
    /// applies. The caller holds `changing`, and what keeps the bundles until now.
    async fn settle(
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
        let kept = |record: Option<&ToolRecord>, customization: &Option<Customization>| {
            let customization = customization.iter();
            let customization = customization.flat_map(|it| [it.bundle, it.made_on]);
            let authors = record.map(|record| record.bundle_hash);
            customization.chain(authors).collect::<Vec<_>>()
        };
        let next = kept(Some(&record), &customization);
        // The personal space must never name a bundle the device could lose: the
        // new ones are kept before it does, and the old let go after.
        let mut meanwhile = next.clone();
        meanwhile.extend(kept(record_before.as_ref(), &customization_before));
        self.blobs.keep_running_bundles(tool_id, &meanwhile).await?;
        self.blobs.flush_to_disk().await?;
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
        if record_before.as_ref() != Some(&record) {
            let installed = PersonalOp::ToolInstalled(record.clone());
            self.personal_space.publish(installed).await?;
        }
        if self.running_bundle(&record).await == record.bundle_hash {
            locked(&self.compiled).insert(tool_id, authors_version);
        } else {
            locked(&self.compiled).remove(&tool_id);
        }
        self.blobs.keep_running_bundles(tool_id, &next).await?;
        Ok(())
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

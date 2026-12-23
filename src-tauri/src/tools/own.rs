//! What a person made theirs of a tool: a version of their own, which runs
//! on this device in the place of the author's and which nobody else gets.
//! It is a whole bundle like any other, with the author's rules and genesis,
//! so the tool stays in its network and on the same data as everyone's.
//!
//! Each time the tool moves to a newer version of its author's, what the
//! person changed is brought onto it, file by file. What can't be waits for
//! the person to have the coding agent do it: meanwhile theirs runs as it
//! was, or, if the rules changed, the author's does.

use std::sync::Arc;

use iroh_blobs::api::TempTag;
use serde::Serialize;
use tool::{BundleHash, NetworkId, Tool, ToolBundle};
use tool_editor::Merged;

use super::{
    Tools, ToolsError, locked,
    versions::{after, compiled},
};
use crate::app_node::{OwnVersion, PersonalOp, ToolRecord};

/// Where a person's own version of a tool stands with its author's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OwnState {
    /// It runs, with everything the author's version has.
    Used,
    /// It runs, without what the author changed since: both changed the same
    /// files.
    ToCombine,
    /// The rules changed since: the author's runs until it is adapted.
    ToAdapt,
}

/// A person's own version and the author's that it could not be brought onto
/// by itself.
pub struct ToCombine {
    pub official: Arc<Tool>,
    /// The author's version with all of the person's that touches no file
    /// the author changed.
    pub merged: Merged,
    /// The author's version the person's was made from.
    pub base: ToolBundle,
    /// What the person had asked for.
    pub asked: Vec<String>,
}

impl OwnVersion {
    /// Under other rules it could misread what is written, or write what is
    /// refused.
    fn runs_on(&self, official: &ToolRecord) -> bool {
        self.rules == official.rules
    }
}

impl Tools {
    pub(super) fn own(&self, tool_id: NetworkId) -> Option<OwnVersion> {
        self.node.personal().borrow().own.get(&tool_id).cloned()
    }

    /// The bundle the tool runs: this person's own, or its author's.
    pub(super) fn running(&self, record: &ToolRecord) -> BundleHash {
        let own = self.own(record.network_id);
        own.filter(|own| own.runs_on(record))
            .map_or(record.bundle_hash, |own| own.bundle)
    }

    pub(super) fn own_state(&self, record: &ToolRecord) -> Option<OwnState> {
        let own = self.own(record.network_id)?;
        Some(if !own.runs_on(record) {
            OwnState::ToAdapt
        } else if own.based_on != record.bundle_hash {
            OwnState::ToCombine
        } else {
            OwnState::Used
        })
    }

    /// Has the tool run this version of its author's, or `own` where it can,
    /// and says so in the personal space. Whoever calls holds the tool's
    /// changes, and what keeps the bundles until now.
    pub(super) async fn settle(
        &self,
        record: ToolRecord,
        official: Arc<Tool>,
        own: Option<OwnVersion>,
    ) -> Result<(), ToolsError> {
        let network_id = record.network_id;
        let (before, owned) = (self.installed(network_id), self.own(network_id));
        // What is the person's is nowhere else, and what it was made from is
        // needed to bring it onto another version.
        let kept = |record: &ToolRecord, own: &Option<OwnVersion>| {
            let own = own.iter().flat_map(|own| [own.bundle, own.based_on]);
            own.chain([record.bundle_hash]).collect::<Vec<_>>()
        };
        let next = kept(&record, &own);
        // The personal space must never name a bundle the device could lose:
        // the new ones are kept before, and the old let go after.
        let mut meanwhile = next.clone();
        meanwhile.extend(before.iter().flat_map(|before| kept(before, &owned)));
        self.blobs.keep_running(network_id, &meanwhile).await?;
        self.blobs.persist().await?;
        if owned != own {
            self.node
                .publish(match own.clone() {
                    Some(own) => PersonalOp::UseOwn { network_id, own },
                    None => PersonalOp::UseOfficial { network_id },
                })
                .await?;
        }
        if before.as_ref() != Some(&record) {
            let record = record.clone();
            self.node.publish(PersonalOp::ToolInstalled(record)).await?;
        }
        if self.running(&record) == record.bundle_hash {
            locked(&self.compiled).insert(network_id, official);
        } else {
            locked(&self.compiled).remove(&network_id);
        }
        self.blobs.keep_running(network_id, &next).await?;
        Ok(())
    }

    /// The person's own, on the author's version `bundle`: as it is where
    /// both changed the same file or the rules are others, for the person to
    /// have it combined, and none where the author has the same already.
    /// Gives what keeps it until it is settled.
    pub(super) async fn brought_onto(
        &self,
        own: OwnVersion,
        official: &Arc<Tool>,
        bundle: BundleHash,
    ) -> Result<(Option<OwnVersion>, Option<TempTag>), ToolsError> {
        if own.rules != official.rules_hash() || own.based_on == bundle {
            return Ok((Some(own), None));
        }
        let (_, merged) = self.merged(&own, official.bundle()).await?;
        if !merged.conflicts.is_empty() {
            return Ok((Some(own), None));
        }
        // Two changes that touch no file in common can still not work
        // together: that too is for the coding agent.
        let Ok(next) = compiled(after(merged.files, official)?).await else {
            return Ok((Some(own), None));
        };
        let (next, kept) = self.blobs.put_bundle(next.bundle()).await?;
        let own = OwnVersion {
            bundle: next,
            based_on: bundle,
            ..own
        };
        Ok(((next != bundle).then_some(own), Some(kept)))
    }

    /// The author's version it was made from, and what it changed of that on
    /// `newest`.
    async fn merged(
        &self,
        own: &OwnVersion,
        newest: &ToolBundle,
    ) -> Result<(ToolBundle, Merged), ToolsError> {
        let base = self.read_bundle(own.based_on).await?;
        let mine = self.read_bundle(own.bundle).await?;
        let merged = tool_editor::merge(&base, newest, &mine);
        Ok((base, merged))
    }

    /// The person's own, if it waits for the coding agent to combine it.
    pub(crate) async fn to_combine(
        &self,
        tool_id: NetworkId,
    ) -> Result<Option<ToCombine>, ToolsError> {
        let record = self.record(tool_id)?;
        let Some(own) = self.own(tool_id) else {
            return Ok(None);
        };
        if self.own_state(&record) == Some(OwnState::Used) {
            return Ok(None);
        }
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        let (base, merged) = self.merged(&own, official.bundle()).await?;
        Ok(Some(ToCombine {
            official,
            merged,
            base,
            asked: own.asked,
        }))
    }

    /// The author's version the tool has, whether the person's own runs in
    /// its place or not.
    pub(crate) fn official(&self, tool_id: NetworkId) -> Result<BundleHash, ToolsError> {
        Ok(self.record(tool_id)?.bundle_hash)
    }

    /// Makes these files the person's own version of the tool, on this
    /// device alone, from the author's version `based_on`, which they were
    /// made from. If the tool moved on since, they are brought onto the one
    /// it has. `asked` is what the person asked for to get here. A change of
    /// the rules is refused: those are everyone's.
    pub async fn keep_own(
        &self,
        tool_id: NetworkId,
        files: ToolBundle,
        based_on: BundleHash,
        asked: Vec<String>,
    ) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let made_from = compiled(self.read_bundle(based_on).await?).await?;
        if self.is_author(&made_from)? {
            return Err(ToolsError::Refused(
                "what the tool's author changes is everyone's".to_string(),
            ));
        }
        let next = compiled(after(files, &made_from)?).await?;
        let rules = next.rules_hash();
        if rules != made_from.rules_hash() {
            return Err(ToolsError::Refused(
                "the rules are the same for everyone: a change of them can only be suggested to the tool's author"
                    .to_string(),
            ));
        }
        let (bundle, _kept) = self.blobs.put_bundle(next.bundle()).await?;
        let before = self.own(tool_id).map(|own| own.asked);
        let own = OwnVersion {
            bundle,
            based_on,
            rules,
            asked: before.into_iter().flatten().chain(asked).collect(),
        };
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        // Edited back to what the author has, it is no longer theirs.
        let own = (bundle != based_on).then_some(own);
        let (own, _brought) = match own {
            Some(own) => {
                self.brought_onto(own, &official, record.bundle_hash)
                    .await?
            }
            None => (None, None),
        };
        self.settle(record, official, own).await
    }

    /// Goes back to the tool as its author has it, and lets go of what was
    /// the person's.
    pub async fn use_official(&self, tool_id: NetworkId) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        self.settle(record, official, None).await
    }
}

#[cfg(test)]
mod tests;

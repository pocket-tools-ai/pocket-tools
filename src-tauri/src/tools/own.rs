//! What a person made theirs of a tool: a view or an mcp of their own, which
//! runs on this device in the place of the author's and which nobody else
//! gets. The rules are always the author's, so the tool stays on the same
//! data as everyone's.
//!
//! Each time the tool moves to a newer version of its author's, what is the
//! person's is brought onto it, file by file. What can't be waits for the
//! person to have the coding agent do it: meanwhile theirs runs as it was,
//! or, if the rules changed, the author's does.

use std::sync::Arc;

use iroh_blobs::api::TempTag;
use serde::Serialize;
use tool::{BundleHash, McpHash, NetworkId, Tool, ToolBundle, ToolParts, ViewHash};
use tool_editor::{Conflict, Merged};

use super::{
    Tools, ToolsError, locked,
    versions::{after, compiled},
};
use crate::app_node::{OwnPart, OwnParts, PersonalOp, ToolRecord};

/// Where what a person made theirs of a tool stands with its author's
/// version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OwnState {
    /// It runs, on the version the tool runs.
    Used,
    /// It runs, without something the author changed since that touches the
    /// same.
    ToCombine,
    /// The rules changed since: the author's runs until it is adapted.
    ToAdapt,
}

/// What a person made theirs and the author's version that it could not be
/// brought onto by itself.
pub struct ToCombine {
    /// The author's version.
    pub official: Arc<Tool>,
    /// That version with all of the person's that touches nothing the author
    /// changed.
    pub merged: Merged,
    /// The version the person's was made from.
    pub base: ToolBundle,
    /// What the person had asked for.
    pub asked: Vec<String>,
}

/// One part a person made theirs, whichever it is: what tells the two apart
/// is only where it goes in a bundle.
struct Part {
    view: Option<ViewHash>,
    mcp: Option<McpHash>,
    rules: tool::RulesHash,
    based_on: BundleHash,
}

impl OwnParts {
    fn parts(&self) -> impl Iterator<Item = Part> {
        let view = self.view.iter().map(|own| Part {
            view: Some(own.hash),
            mcp: None,
            rules: own.rules,
            based_on: own.based_on,
        });
        let mcp = self.mcp.iter().map(|own| Part {
            view: None,
            mcp: Some(own.hash),
            rules: own.rules,
            based_on: own.based_on,
        });
        view.chain(mcp)
    }

    fn asked(&self) -> Vec<String> {
        let view = self.view.iter().flat_map(|own| &own.asked);
        let mcp = self.mcp.iter().flat_map(|own| &own.asked);
        let mut asked: Vec<String> = Vec::new();
        for request in view.chain(mcp) {
            if !asked.contains(request) {
                asked.push(request.clone());
            }
        }
        asked
    }
}

/// The part that `next` has and the author's version hasn't, if it is
/// another.
fn unlike<H: PartialEq>(
    next: H,
    official: H,
    rules: tool::RulesHash,
    based_on: BundleHash,
    asked: Vec<String>,
) -> Option<OwnPart<H>> {
    (next != official).then_some(OwnPart {
        hash: next,
        rules,
        based_on,
        asked,
    })
}

impl Tools {
    pub(super) fn own(&self, tool_id: NetworkId) -> OwnParts {
        let personal = self.node.personal();
        let own = personal.borrow().own.get(&tool_id).cloned();
        own.unwrap_or_default()
    }

    /// The bundle the tool runs: its author's version, with the parts this
    /// person made theirs that were made for its rules.
    pub(super) async fn running(&self, record: &ToolRecord) -> Result<BundleHash, ToolsError> {
        let own = self.own(record.network_id);
        let (running, _kept) = self.standing_on(record.bundle_hash, &own).await?;
        Ok(running)
    }

    async fn standing_on(
        &self,
        official: BundleHash,
        own: &OwnParts,
    ) -> Result<(BundleHash, Option<TempTag>), ToolsError> {
        if own.parts().next().is_none() {
            return Ok((official, None));
        }
        let rules = self.parts_of(official).await?.rules;
        let view = own.view.as_ref().filter(|own| own.rules == rules);
        let mcp = own.mcp.as_ref().filter(|own| own.rules == rules);
        let (running, kept) = self
            .with_parts(official, view.map(|own| own.hash), mcp.map(|own| own.hash))
            .await?;
        Ok((running, Some(kept)))
    }

    async fn parts_of(&self, bundle: BundleHash) -> Result<ToolParts, ToolsError> {
        let parts = self.blobs.bundle_parts(bundle).await;
        parts.ok_or(ToolsError::NoBundle)
    }

    async fn with_parts(
        &self,
        bundle: BundleHash,
        view: Option<ViewHash>,
        mcp: Option<McpHash>,
    ) -> Result<(BundleHash, TempTag), ToolsError> {
        let made = self.blobs.bundle_with(bundle, view, mcp).await?;
        made.ok_or(ToolsError::NoBundle)
    }

    pub(super) async fn own_state(&self, record: &ToolRecord) -> Option<OwnState> {
        let own = self.own(record.network_id);
        own.parts().next()?;
        let rules = self.parts_of(record.bundle_hash).await.ok()?.rules;
        Some(if own.parts().any(|own| own.rules != rules) {
            OwnState::ToAdapt
        } else if own.parts().any(|own| own.based_on != record.bundle_hash) {
            OwnState::ToCombine
        } else {
            OwnState::Used
        })
    }

    /// Everything the tool runs from, and may again: its author's version,
    /// what it runs, and for each part that is the person's, the version it
    /// was made from and that version with it. Nobody else has what is the
    /// person's.
    async fn bundles_of(
        &self,
        official: BundleHash,
        own: &OwnParts,
    ) -> Result<(Vec<BundleHash>, Vec<TempTag>), ToolsError> {
        let (running, kept) = self.standing_on(official, own).await?;
        let mut bundles = vec![official, running];
        let mut kept: Vec<TempTag> = kept.into_iter().collect();
        for part in own.parts() {
            let (made, keeps) = self.with_parts(part.based_on, part.view, part.mcp).await?;
            bundles.extend([part.based_on, made]);
            kept.push(keeps);
        }
        Ok((bundles, kept))
    }

    /// Has the tool run this version of its author's, with what is the
    /// person's of it, and says so in the personal space. Whoever calls holds
    /// the tool's changes.
    pub(super) async fn settle(
        &self,
        record: ToolRecord,
        official: Arc<Tool>,
        own: OwnParts,
    ) -> Result<(), ToolsError> {
        let network_id = record.network_id;
        let before = self.installed(network_id);
        let owned = self.own(network_id);
        let (bundles, _kept) = self.bundles_of(record.bundle_hash, &own).await?;
        // What is written must never name anything the device could lose: the
        // new is kept before, and the old let go after.
        let mut meanwhile = bundles.clone();
        let mut _kept_before = Vec::new();
        if let Some(before) = &before {
            let (old, kept) = self.bundles_of(before.bundle_hash, &owned).await?;
            meanwhile.extend(old);
            _kept_before = kept;
        }
        self.blobs.keep_running(network_id, &meanwhile).await?;
        self.blobs.persist().await?;
        // The person's first: until the version it was made from is the one
        // recorded, it runs on the one before, which has the same rules.
        for op in changes(network_id, &owned, &own) {
            self.node.publish(op).await?;
        }
        if before.as_ref() != Some(&record) {
            self.node.publish(PersonalOp::ToolInstalled(record)).await?;
        }
        if own == OwnParts::default() {
            locked(&self.compiled).insert(network_id, official);
        } else {
            locked(&self.compiled).remove(&network_id);
        }
        self.blobs.keep_running(network_id, &bundles).await?;
        Ok(())
    }

    /// What is the person's, on another version of the author's: as it is
    /// where the two changed the same file or the rules are others, for the
    /// person to have it combined. What the version has already is no longer
    /// the person's. Gives what keeps it until it is settled.
    pub(super) async fn brought_onto(
        &self,
        own: OwnParts,
        official: &Arc<Tool>,
        bundle: BundleHash,
    ) -> Result<(OwnParts, Vec<TempTag>), ToolsError> {
        let parts = official.parts();
        let mut brought = own.clone();
        let mut kept = Vec::new();
        for part in own.parts() {
            if part.rules != parts.rules || part.based_on == bundle {
                continue;
            }
            let (_, merged) = self.merged(&part, official.bundle()).await?;
            if !merged.conflicts.is_empty() {
                continue;
            }
            // Two changes that touch no file in common can still not work
            // together: that too is for the coding agent.
            let Ok(next) = compiled(after(merged.files, official)?).await else {
                continue;
            };
            kept.extend(self.blobs.put_bundle(next.bundle()).await?.1);
            let next = next.parts();
            if let (Some(_), Some(own)) = (part.view, &own.view) {
                let asked = own.asked.clone();
                brought.view = unlike(next.view, parts.view, parts.rules, bundle, asked);
            }
            if let (Some(_), Some(own)) = (part.mcp, &own.mcp) {
                let asked = own.asked.clone();
                brought.mcp = unlike(next.mcp, parts.mcp, parts.rules, bundle, asked);
            }
        }
        Ok((brought, kept))
    }

    /// The version one part was made from, and that part on `newest`.
    async fn merged(
        &self,
        part: &Part,
        newest: &ToolBundle,
    ) -> Result<(ToolBundle, Merged), ToolsError> {
        let (made, _kept) = self.with_parts(part.based_on, part.view, part.mcp).await?;
        let base = self.read_bundle(part.based_on).await?;
        let made = self.read_bundle(made).await?;
        let merged = tool_editor::merge(&base, newest, &made);
        Ok((base, merged))
    }

    /// What waits for the coding agent to combine it, if anything of the
    /// person's does.
    pub(crate) async fn to_combine(
        &self,
        tool_id: NetworkId,
    ) -> Result<Option<ToCombine>, ToolsError> {
        let record = self.record(tool_id)?;
        if matches!(self.own_state(&record).await, None | Some(OwnState::Used)) {
            return Ok(None);
        }
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        let own = self.own(tool_id);
        let mut files = official.bundle().clone();
        let mut base = None;
        let mut conflicts: Vec<Conflict> = Vec::new();
        for part in own.parts() {
            let (made_from, merged) = self.merged(&part, &files).await?;
            files = merged.files;
            conflicts.extend(merged.conflicts);
            if part.based_on != record.bundle_hash {
                base.get_or_insert(made_from);
            }
        }
        Ok(base.map(|base| ToCombine {
            official,
            merged: Merged { files, conflicts },
            base,
            asked: own.asked(),
        }))
    }

    /// The author's version the tool runs, with or without anything of the
    /// person's.
    pub(crate) fn official(&self, tool_id: NetworkId) -> Result<BundleHash, ToolsError> {
        Ok(self.record(tool_id)?.bundle_hash)
    }

    /// Makes these files the person's own of the tool, for this device
    /// alone: what they change of the view and mcp of the author's version
    /// `based_on`, which they were made from. If the tool moved on since,
    /// they are brought onto the one it runs. `asked` is what the person
    /// asked for to get here. A change of the rules is refused:
    /// those are everyone's.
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
        let (parts, theirs) = (next.parts(), made_from.parts());
        if parts.rules != theirs.rules {
            return Err(ToolsError::Refused(
                "the rules are the same for everyone: a change of them can only be suggested to the tool's author"
                    .to_string(),
            ));
        }
        let (_, _kept) = self.blobs.put_bundle(next.bundle()).await?;
        let before = self.own(tool_id);
        let mut all_asked = before.asked();
        all_asked.extend(asked);
        let (view, mcp, asked) = (parts.view, parts.mcp, all_asked);
        let own = OwnParts {
            view: unlike(view, theirs.view, parts.rules, based_on, asked.clone()),
            mcp: unlike(mcp, theirs.mcp, parts.rules, based_on, asked),
        };
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        let (own, _brought) = self
            .brought_onto(own, &official, record.bundle_hash)
            .await?;
        self.settle(record, official, own).await
    }

    /// Goes back to the tool as its author has it, and lets go of what was
    /// the person's.
    pub async fn use_official(&self, tool_id: NetworkId) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let official = compiled(self.read_bundle(record.bundle_hash).await?).await?;
        self.settle(record, official, OwnParts::default()).await
    }
}

/// What to say in the personal space for `before` to become `after`.
fn changes(network_id: NetworkId, before: &OwnParts, after: &OwnParts) -> Vec<PersonalOp> {
    let mut ops = Vec::new();
    if before.view != after.view {
        ops.push(match after.view.clone() {
            Some(view) => PersonalOp::UseView { network_id, view },
            None => PersonalOp::UseOfficialView { network_id },
        });
    }
    if before.mcp != after.mcp {
        ops.push(match after.mcp.clone() {
            Some(mcp) => PersonalOp::UseMcp { network_id, mcp },
            None => PersonalOp::UseOfficialMcp { network_id },
        });
    }
    ops
}

#[cfg(test)]
mod tests;

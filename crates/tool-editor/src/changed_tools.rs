//! While one tool is edited, others of the person's may change with it: for
//! it to call a function of another, that one may need the function first.
//! See `docs/bridged-calls.md`.

use std::{collections::BTreeMap, sync::Arc};

use tool::{NetworkId, Tool, ToolBundle};

use crate::{
    draft::own_files,
    merge::{Merged, merge},
};

/// One of the person's tools that is not the one being edited, as it is on
/// this device.
#[derive(Clone)]
pub struct OtherTool {
    pub tool: Arc<Tool>,
    pub is_mine: bool,
}

/// Another tool that changes with the one being edited.
#[derive(Clone)]
pub struct ChangedTool {
    before: OtherTool,
    files: ToolBundle,
}

pub type ChangedTools = BTreeMap<NetworkId, ChangedTool>;

impl ChangedTool {
    /// Nothing if these are the files it had before.
    pub(crate) fn new(before: OtherTool, files: &ToolBundle) -> Option<Self> {
        let files = own_files(files);
        let is_changed = files != own_files(before.tool.bundle());
        is_changed.then_some(ChangedTool { before, files })
    }

    pub fn before(&self) -> &OtherTool {
        &self.before
    }

    pub(crate) fn files(&self) -> &ToolBundle {
        &self.files
    }

    /// The same change on the version that is on this device now.
    pub fn merge_into(&self, now: &Tool) -> Merged {
        merge(self.before.tool.bundle(), now.bundle(), &self.files)
    }

    pub(crate) fn next_version(&self) -> ToolBundle {
        self.files.clone().as_version_after(&self.before.tool)
    }
}

/// The changes that can still be made to the tools as they are now. One to a
/// tool that is gone, or that itself changed in the same place, is left out:
/// it has to be made again.
pub(crate) fn rebase_changes_onto_current_tools(
    changed_tools: &ChangedTools,
    other_tools: &[OtherTool],
) -> ChangedTools {
    let still_to_make = other_tools.iter().filter_map(|now| {
        let tool_id = now.tool.network_id();
        let merged = changed_tools.get(&tool_id)?.merge_into(&now.tool);
        if !merged.conflicts.is_empty() {
            return None;
        }
        Some((tool_id, ChangedTool::new(now.clone(), &merged.files)?))
    });
    still_to_make.collect()
}

/// `other_tools` with the changes made to them. One that they keep from
/// working is as it was.
pub(crate) fn with_changes(
    other_tools: &[OtherTool],
    changed_tools: &ChangedTools,
) -> Vec<OtherTool> {
    let with_its_change = |other: &OtherTool| {
        let changed = changed_tools.get(&other.tool.network_id())?;
        let tool = Arc::new(changed.next_version().compile().ok()?);
        Some(OtherTool {
            tool,
            is_mine: other.is_mine,
        })
    };
    other_tools
        .iter()
        .map(|other| with_its_change(other).unwrap_or_else(|| other.clone()))
        .collect()
}

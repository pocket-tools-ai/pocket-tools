//! Another tool may change with the one being edited, for this one to call a new
//! function of it. See `docs/bridged-calls.md`.

use std::{collections::BTreeMap, sync::Arc};

use tool::{Tool, ToolBundle, ToolId};

use crate::{
    draft::own_files,
    merge::{Merged, merge},
};

#[derive(Clone)]
pub struct OtherTool {
    pub tool: Arc<Tool>,
    pub is_author: bool,
}

#[derive(Clone)]
pub struct ChangedTool {
    before: OtherTool,
    files: ToolBundle,
}

pub type ChangedTools = BTreeMap<ToolId, ChangedTool>;

impl ChangedTool {
    /// None if these are the files it had before.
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

    pub fn changes_rules(&self) -> bool {
        self.files.rules_hash() != self.before.tool.rules_hash()
    }

    pub fn merge_into(&self, now: &Tool) -> Merged {
        merge(self.before.tool.bundle(), now.bundle(), &self.files)
    }

    pub(crate) fn next_version(&self) -> ToolBundle {
        self.files.clone().as_version_after(&self.before.tool)
    }
}

/// Leaves out a change to a tool that is gone, or that itself changed in the same
/// place: it has to be made again.
pub(crate) fn rebase_changes_onto_current_tools(
    changed_tools: &ChangedTools,
    other_tools: &[OtherTool],
) -> ChangedTools {
    let still_to_make = other_tools.iter().filter_map(|now| {
        let tool_id = now.tool.id();
        let merged = changed_tools.get(&tool_id)?.merge_into(&now.tool);
        if !merged.conflicts.is_empty() {
            return None;
        }
        Some((tool_id, ChangedTool::new(now.clone(), &merged.files)?))
    });
    still_to_make.collect()
}

/// A tool that its changes keep from working is as it was.
pub(crate) fn with_changes(
    other_tools: &[OtherTool],
    changed_tools: &ChangedTools,
) -> Vec<OtherTool> {
    let with_its_change = |other: &OtherTool| {
        let changed = changed_tools.get(&other.tool.id())?;
        let tool = Arc::new(changed.next_version().compile().ok()?);
        Some(OtherTool {
            tool,
            is_author: other.is_author,
        })
    };
    other_tools
        .iter()
        .map(|other| with_its_change(other).unwrap_or_else(|| other.clone()))
        .collect()
}

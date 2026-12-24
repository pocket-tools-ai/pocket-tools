//! The person's other tools, as the coding agent finds them while it changes
//! one: for that one to call a function of another, the other may need it
//! first. See `docs/bridged-calls.md`.

use std::{collections::BTreeMap, sync::Arc};

use tool::{NetworkId, Tool, ToolBundle};

use crate::{
    draft::own_files,
    merge::{Merged, merge},
};

/// What can be changed of a tool while another is edited: its functions, how
/// it says it is built and what its rules are meant to accept. For the rest,
/// it has a tool editor of its own.
pub(crate) fn can_change_while_editing_another(path: &str) -> bool {
    path == "AGENTS.md" || path == "scenarios.json" || path.starts_with("functions/")
}

/// Another tool of the person's, with what was changed in it.
#[derive(Clone)]
pub struct OtherToolDraft {
    /// The version on this device when it was drafted.
    installed: Arc<Tool>,
    pub is_mine: bool,
    files: Arc<ToolBundle>,
    is_changed: bool,
}

impl OtherToolDraft {
    pub fn of(installed: Arc<Tool>, is_mine: bool) -> Self {
        OtherToolDraft {
            files: Arc::new(own_files(installed.bundle())),
            installed,
            is_mine,
            is_changed: false,
        }
    }

    pub fn tool_id(&self) -> NetworkId {
        self.installed.network_id()
    }

    pub fn installed(&self) -> &Tool {
        &self.installed
    }

    pub fn files(&self) -> &ToolBundle {
        &self.files
    }

    pub fn is_changed(&self) -> bool {
        self.is_changed
    }

    fn replace_files(&mut self, files: ToolBundle) {
        self.is_changed = files != own_files(self.installed.bundle());
        self.files = Arc::new(files);
    }

    /// What was changed, brought onto the version on this device now.
    pub fn merge_onto(&self, installed_now: &Tool) -> Merged {
        merge(self.installed.bundle(), installed_now.bundle(), &self.files)
    }

    pub fn next_version(&self) -> ToolBundle {
        ToolBundle::clone(&self.files).as_version_after(&self.installed)
    }

    /// The tool as drafted, or nothing if what was changed keeps it from
    /// working.
    pub fn compiled(&self) -> Option<Arc<Tool>> {
        if !self.is_changed {
            return Some(self.installed.clone());
        }
        self.next_version().compile().ok().map(Arc::new)
    }
}

#[derive(Clone, Default)]
pub struct OtherToolDrafts(BTreeMap<NetworkId, OtherToolDraft>);

impl OtherToolDrafts {
    /// Takes the tools as they are on this device now, and keeps what was
    /// changed in them. Where the tool itself has changed the same since,
    /// that is dropped: only then can it be asked for again.
    pub(crate) fn update_to(&mut self, unchanged: Vec<OtherToolDraft>) {
        let changed_before = std::mem::take(&mut self.0);
        for mut other_tool in unchanged {
            let tool_id = other_tool.tool_id();
            if let Some(before) = changed_before.get(&tool_id).filter(|it| it.is_changed) {
                let merged = before.merge_onto(&other_tool.installed);
                if merged.conflicts.is_empty() {
                    other_tool.replace_files(merged.files);
                }
            }
            self.0.insert(tool_id, other_tool);
        }
    }

    pub(crate) fn get(&self, tool_id: &NetworkId) -> Option<&OtherToolDraft> {
        self.0.get(tool_id)
    }

    pub(crate) fn replace_files(&mut self, tool_id: &NetworkId, files: ToolBundle) {
        if let Some(other_tool) = self.0.get_mut(tool_id) {
            other_tool.replace_files(files);
        }
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = &OtherToolDraft> {
        self.0.values()
    }

    pub fn changed(&self) -> impl Iterator<Item = &OtherToolDraft> {
        self.all().filter(|other_tool| other_tool.is_changed)
    }

    pub(crate) fn remove(&mut self, tool_id: &NetworkId) {
        self.0.remove(tool_id);
    }

    /// One line for each tool, then one for each of its functions and of the
    /// external ones it calls.
    pub(crate) fn listing(&self) -> String {
        if self.0.is_empty() {
            return "The person has no other tools.".to_string();
        }
        let lines: Vec<String> = self.all().flat_map(lines_about).collect();
        lines.join("\n")
    }
}

fn lines_about(other_tool: &OtherToolDraft) -> Vec<String> {
    let author = if other_tool.is_mine {
        "the person made it"
    } else {
        "someone else made it"
    };
    let tool = other_tool.compiled();
    let tool = tool.as_ref().unwrap_or(&other_tool.installed);
    let mut lines = vec![format!(
        "- {} \"{}\" ({author})",
        other_tool.tool_id(),
        tool.name()
    )];
    for (name, function) in tool.functions() {
        let description = &function.definition.description;
        lines.push(format!("  - has functions/{name}: {description}"));
    }
    for (name, definition) in tool.external_functions() {
        let description = &definition.description;
        lines.push(format!(
            "  - calls external-functions/{name}.json: {description}"
        ));
    }
    lines
}

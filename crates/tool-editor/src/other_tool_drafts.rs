//! The person's other tools, as whoever changes one sees them: to connect
//! it with another, that one may have to change too. See
//! `docs/bridged-calls.md`.

use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

use tool::{NetworkId, Tool, ToolBundle};

use crate::draft::own_files;

/// What can be changed of another tool from here: its functions, how it says
/// it is built and what its rules are meant to accept. For the rest, it has a
/// tool editor of its own.
pub(crate) fn may_change(path: &str) -> bool {
    path == "AGENTS.md" || path == "scenarios.json" || path.starts_with("functions/")
}

/// Another tool of the person's, with what was changed in it here.
#[derive(Clone)]
pub struct OtherToolDraft {
    running: Arc<Tool>,
    pub is_mine: bool,
    changed: Option<Arc<ToolBundle>>,
}

impl OtherToolDraft {
    pub fn new(running: Arc<Tool>, is_mine: bool) -> Self {
        OtherToolDraft {
            running,
            is_mine,
            changed: None,
        }
    }

    /// The version this device ran when the first change to it began.
    pub fn running(&self) -> &Arc<Tool> {
        &self.running
    }

    pub fn files(&self) -> Cow<'_, ToolBundle> {
        match &self.changed {
            Some(changed) => Cow::Borrowed(changed),
            None => Cow::Owned(own_files(self.running.bundle())),
        }
    }

    pub fn is_changed(&self) -> bool {
        self.changed.is_some()
    }

    fn change(&mut self, files: ToolBundle) {
        let undone = files == own_files(self.running.bundle());
        self.changed = (!undone).then(|| Arc::new(files));
    }

    pub fn next_version(&self) -> ToolBundle {
        self.files().into_owned().as_version_after(&self.running)
    }

    /// The tool as it is here, compiled; nothing if what was changed keeps
    /// it from working.
    pub fn compiled(&self) -> Option<Arc<Tool>> {
        if !self.is_changed() {
            return Some(self.running.clone());
        }
        self.next_version().compile().ok().map(Arc::new)
    }
}

#[derive(Clone, Default)]
pub struct OtherToolDrafts(BTreeMap<NetworkId, OtherToolDraft>);

impl OtherToolDrafts {
    /// As they are on this device now, but for those changed here.
    pub(crate) fn refresh(&mut self, on_this_device: Vec<OtherToolDraft>) {
        let mut now: BTreeMap<_, _> = on_this_device
            .into_iter()
            .map(|other| (other.running.network_id(), other))
            .collect();
        for (tool_id, changed) in std::mem::take(&mut self.0) {
            if changed.is_changed() && now.contains_key(&tool_id) {
                now.insert(tool_id, changed);
            }
        }
        self.0 = now;
    }

    pub(crate) fn get(&self, tool_id: &NetworkId) -> Option<&OtherToolDraft> {
        self.0.get(tool_id)
    }

    pub(crate) fn change(&mut self, tool_id: &NetworkId, files: ToolBundle) {
        if let Some(other) = self.0.get_mut(tool_id) {
            other.change(files);
        }
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = &OtherToolDraft> {
        self.0.values()
    }

    pub fn changed(&self) -> impl Iterator<Item = (NetworkId, &OtherToolDraft)> {
        self.0
            .iter()
            .filter(|(_, other)| other.is_changed())
            .map(|(tool_id, other)| (*tool_id, other))
    }

    pub(crate) fn remove(&mut self, tool_id: &NetworkId) {
        self.0.remove(tool_id);
    }
}

/// One line for each, with its functions and the external ones it calls.
pub(crate) fn listing(others: &OtherToolDrafts) -> String {
    if others.0.is_empty() {
        return "The person has no other tools.".to_string();
    }
    let lines: Vec<String> = others
        .0
        .iter()
        .map(|(tool_id, other)| {
            let whose = if other.is_mine {
                "the person made it"
            } else {
                "someone else made it"
            };
            let tool = other.compiled().unwrap_or_else(|| other.running.clone());
            let mut line = format!("- {tool_id} \"{}\" ({whose})", tool.name());
            let functions = tool.functions().iter();
            let functions = functions.map(|(name, function)| {
                format!(
                    "\n  - has functions/{name}: {}",
                    function.definition.description
                )
            });
            let external_functions = tool.external_functions().iter();
            let external_functions = external_functions.map(|(name, definition)| {
                format!(
                    "\n  - calls external-functions/{name}.json: {}",
                    definition.description
                )
            });
            line.extend(functions.chain(external_functions));
            line
        })
        .collect();
    lines.join("\n")
}

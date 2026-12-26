//! What changed of the tools, for whoever shows them to read it again.

use std::collections::HashMap;

use tool::{FunctionHash, NetworkId};
use tool_node::KnownVersions;

use super::ToolsRuntime;
use crate::personal_space::{DecidedPermissions, Permission, ToolRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolsChange {
    /// Which tools there are, or what one is called or looks like.
    InstalledTools,
    Tool {
        tool_id: NetworkId,
    },
    ToolVersions {
        tool_id: NetworkId,
    },
    ToolChangeRequests {
        tool_id: NetworkId,
    },
}

/// Everything there is to show of the tools comes from these: the
/// record of each in the personal space, and what each one's network last
/// said of its versions. Whatever differs between two of them is what
/// changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolsSnapshot {
    records: Vec<ToolRecord>,
    decided_permissions: HashMap<(NetworkId, FunctionHash), DecidedPermissions>,
    microphone_permissions: HashMap<NetworkId, Permission>,
    known_versions: HashMap<NetworkId, KnownVersions>,
}

impl ToolsSnapshot {
    pub fn changed_since(&self, before: &ToolsSnapshot) -> Vec<ToolsChange> {
        let mut changed = Vec::new();
        let mut tell = |change: ToolsChange| {
            if !changed.contains(&change) {
                changed.push(change);
            }
        };
        // The list shows what each tool is called, from the files of the
        // version it runs.
        if self.records != before.records {
            tell(ToolsChange::InstalledTools);
        }
        let record = |of: &ToolsSnapshot, tool_id: NetworkId| {
            of.records
                .iter()
                .find(|record| record.network_id == tool_id)
                .cloned()
        };
        for tool_id in self.records.iter().chain(&before.records) {
            let tool_id = tool_id.network_id;
            if record(self, tool_id) != record(before, tool_id) {
                tell(ToolsChange::Tool { tool_id });
            }
        }
        let (now, then) = (&self.decided_permissions, &before.decided_permissions);
        for call in now.keys().chain(then.keys()) {
            if now.get(call) != then.get(call) {
                let (caller, _) = *call;
                tell(ToolsChange::Tool { tool_id: caller });
            }
        }
        let (now, then) = (&self.microphone_permissions, &before.microphone_permissions);
        for tool_id in now.keys().chain(then.keys()) {
            if now.get(tool_id) != then.get(tool_id) {
                tell(ToolsChange::Tool { tool_id: *tool_id });
            }
        }
        for &tool_id in self
            .known_versions
            .keys()
            .chain(before.known_versions.keys())
        {
            let (now, then) = (
                self.known_versions.get(&tool_id),
                before.known_versions.get(&tool_id),
            );
            if now == then {
                continue;
            }
            // Whether a request is behind `main` depends on the versions too.
            tell(ToolsChange::ToolChangeRequests { tool_id });
            if now.map(|known| &known.versions) != then.map(|known| &known.versions) {
                tell(ToolsChange::ToolVersions { tool_id });
            }
        }
        changed
    }
}

impl ToolsRuntime {
    pub fn snapshot(&self) -> ToolsSnapshot {
        ToolsSnapshot {
            records: self.tool_records(),
            decided_permissions: self
                .personal_space
                .contents()
                .borrow()
                .decided_permissions
                .clone(),
            microphone_permissions: self
                .personal_space
                .contents()
                .borrow()
                .microphone_permissions
                .clone(),
            known_versions: self.known_versions.borrow().clone(),
        }
    }

    /// What changes from now on, each time it does: a tool is installed,
    /// moves to another version or goes, here or on another of the
    /// person's devices, or a tool's network hears of its versions and
    /// change requests.
    pub fn changes(&self) -> impl futures::Stream<Item = Vec<ToolsChange>> + Send + use<> {
        let tools = self.clone();
        let mut personal = self.personal_space.contents();
        let mut known_versions = self.known_versions.subscribe();
        let mut before = self.snapshot();
        async_stream::stream! {
            loop {
                tokio::select! {
                    changed = personal.changed() => if changed.is_err() { break },
                    changed = known_versions.changed() => if changed.is_err() { break },
                }
                let now = tools.snapshot();
                let changed = now.changed_since(&before);
                before = now;
                if !changed.is_empty() {
                    yield changed;
                }
            }
        }
    }
}

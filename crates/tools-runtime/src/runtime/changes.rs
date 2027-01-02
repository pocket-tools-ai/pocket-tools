use std::collections::{BTreeMap, HashMap, HashSet};

use tool::{DefinitionHash, ExternalDomain, OpHash, ToolId};
use tool_node::KnownVersions;

use super::ToolsRuntime;
use crate::personal_space::{DecidedPermissions, Permission, ToolRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolsChange {
    /// Also when a tool's name or icon changes, or its authors have versions to merge.
    InstalledTools,
    Tool {
        tool_id: ToolId,
    },
    ToolChangeRequests {
        tool_id: ToolId,
    },
}

/// Everything shown of the tools comes from these: what differs between two of
/// them is what changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolsSnapshot {
    records: Vec<ToolRecord>,
    decided_permissions: HashMap<(ToolId, DefinitionHash), DecidedPermissions>,
    microphone_permissions: HashMap<ToolId, Permission>,
    outside_links_permissions: HashMap<ToolId, Permission>,
    external_domain_permissions: HashMap<ToolId, BTreeMap<ExternalDomain, Permission>>,
    dismissed_change_requests: HashMap<ToolId, HashSet<OpHash>>,
    seen_change_request_answers: HashMap<ToolId, HashSet<OpHash>>,
    known_versions: HashMap<ToolId, KnownVersions>,
}

impl ToolsSnapshot {
    pub fn changed_since(&self, before: &ToolsSnapshot) -> Vec<ToolsChange> {
        let mut changed = Vec::new();
        let mut tell = |change: ToolsChange| {
            if !changed.contains(&change) {
                changed.push(change);
            }
        };
        // The list shows each tool's name, from the files of the version it runs.
        if self.records != before.records {
            tell(ToolsChange::InstalledTools);
        }
        let record = |of: &ToolsSnapshot, tool_id: ToolId| {
            of.records
                .iter()
                .find(|record| record.tool_id() == tool_id)
                .cloned()
        };
        for tool_id in self.records.iter().chain(&before.records) {
            let tool_id = tool_id.tool_id();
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
        for (now, then) in [
            (&self.microphone_permissions, &before.microphone_permissions),
            (
                &self.outside_links_permissions,
                &before.outside_links_permissions,
            ),
        ] {
            for tool_id in now.keys().chain(then.keys()) {
                if now.get(tool_id) != then.get(tool_id) {
                    tell(ToolsChange::Tool { tool_id: *tool_id });
                }
            }
        }
        let (now, then) = (
            &self.external_domain_permissions,
            &before.external_domain_permissions,
        );
        for tool_id in now.keys().chain(then.keys()) {
            if now.get(tool_id) != then.get(tool_id) {
                tell(ToolsChange::Tool { tool_id: *tool_id });
            }
        }
        for (now, then) in [
            (
                &self.dismissed_change_requests,
                &before.dismissed_change_requests,
            ),
            (
                &self.seen_change_request_answers,
                &before.seen_change_request_answers,
            ),
        ] {
            for tool_id in now.keys().chain(then.keys()) {
                if now.get(tool_id) != then.get(tool_id) {
                    tell(ToolsChange::ToolChangeRequests { tool_id: *tool_id });
                }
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
            let who = |known: Option<&KnownVersions>| {
                known.map(|known| (known.authors.clone(), known.is_waiting_to_be_author))
            };
            if who(now) != who(then) {
                tell(ToolsChange::Tool { tool_id });
            }
            let has_to_merge = |known: Option<&KnownVersions>| {
                known.is_some_and(|known| known.has_versions_to_merge)
            };
            if has_to_merge(now) != has_to_merge(then) {
                tell(ToolsChange::InstalledTools);
            }
        }
        changed
    }
}

impl ToolsRuntime {
    pub fn snapshot(&self) -> ToolsSnapshot {
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        ToolsSnapshot {
            records: personal.tools.clone(),
            decided_permissions: personal.decided_permissions.clone(),
            microphone_permissions: personal.microphone_permissions.clone(),
            outside_links_permissions: personal.outside_links_permissions.clone(),
            external_domain_permissions: personal.external_domain_permissions.clone(),
            dismissed_change_requests: personal.dismissed_change_requests.clone(),
            seen_change_request_answers: personal.seen_change_request_answers.clone(),
            known_versions: self.known_versions.borrow().clone(),
        }
    }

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

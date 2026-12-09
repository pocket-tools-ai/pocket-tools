use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool_node::{Log, SnapshotTopic};

use crate::ToolKey;

/// What the owner says about the tool: what it's called, and where it came
/// from if it is a clone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloned_from: Option<ClonedFrom>,
}

/// The tool and version a clone was made from: a pointer back, nothing more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClonedFrom {
    pub tool: String,
    pub version: String,
}

/// How a version that changes the rules carries the data over from the
/// network of the version before it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Migration {
    pub from_rules: String,
    pub from_bundle: String,
    /// Where in the old network the migration started: every public topic
    /// and its heads.
    pub snapshot: Vec<SnapshotTopic>,
    /// The hash of every operation the migration makes, in order.
    pub checksum: String,
}

/// One version of the tool: the hash of its zip, which any device fetches
/// and checks, and the hash of its rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// The operation that published it; empty before it is published.
    #[serde(skip)]
    pub hash: String,
    pub bundle: String,
    pub rules: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration: Option<Migration>,
}

impl Version {
    pub fn payload(&self) -> Value {
        serde_json::to_value(self).expect("plain JSON")
    }
}

/// Someone's suggested change: a whole edited bundle, built on a version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    pub hash: String,
    pub author: String,
    pub timestamp: u64,
    pub bundle: String,
    pub rules: String,
    pub based_on: String,
    pub summary: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangeRequestPayload {
    bundle: String,
    rules: String,
    based_on: String,
    summary: String,
}

/// A tool's topic, read: the owner's latest description, every version in
/// the order the owner published them, and every change request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolState {
    pub key: ToolKey,
    pub description: Option<Description>,
    pub versions: Vec<Version>,
    pub change_requests: Vec<ChangeRequest>,
}

impl ToolState {
    /// Only the owner's own log counts for the description and versions: the
    /// rules refuse anyone else's already, and one log has one order, so
    /// there is always one latest version.
    pub fn read(key: &ToolKey, logs: &[Log]) -> Self {
        let mut state = ToolState {
            key: key.clone(),
            description: None,
            versions: Vec::new(),
            change_requests: Vec::new(),
        };
        for log in logs {
            let is_owner = log.author == key.owner();
            for op in &log.ops {
                match op.op_type.as_str() {
                    "description" if is_owner => {
                        if let Ok(description) = serde_json::from_value(op.payload.clone()) {
                            state.description = Some(description);
                        }
                    }
                    "version" if is_owner => {
                        if let Ok(mut version) =
                            serde_json::from_value::<Version>(op.payload.clone())
                        {
                            version.hash = op.hash.clone();
                            state.versions.push(version);
                        }
                    }
                    "change-request" => {
                        if let Ok(payload) =
                            serde_json::from_value::<ChangeRequestPayload>(op.payload.clone())
                        {
                            state.change_requests.push(ChangeRequest {
                                hash: op.hash.clone(),
                                author: op.author.clone(),
                                timestamp: op.timestamp,
                                bundle: payload.bundle,
                                rules: payload.rules,
                                based_on: payload.based_on,
                                summary: payload.summary,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        state
            .change_requests
            .sort_by(|a, b| (a.timestamp, &a.hash).cmp(&(b.timestamp, &b.hash)));
        state
    }

    pub fn latest_version(&self) -> Option<&Version> {
        self.versions.last()
    }

    pub fn version(&self, hash: &str) -> Option<&Version> {
        self.versions.iter().find(|version| version.hash == hash)
    }

    /// The version a migration started from: the latest one before `version`
    /// with the rules and bundle it names.
    pub fn migrated_from(&self, version: &Version) -> Option<&Version> {
        let migration = version.migration.as_ref()?;
        let position = self.versions.iter().position(|v| v.hash == version.hash)?;
        self.versions[..position]
            .iter()
            .rev()
            .find(|v| v.rules == migration.from_rules && v.bundle == migration.from_bundle)
    }

    /// Change requests no version has accepted yet.
    pub fn open_change_requests(&self) -> Vec<&ChangeRequest> {
        let accepted: HashSet<&str> = self
            .versions
            .iter()
            .filter_map(|version| version.accepts.as_deref())
            .collect();
        self.change_requests
            .iter()
            .filter(|request| !accepted.contains(request.hash.as_str()))
            .collect()
    }
}

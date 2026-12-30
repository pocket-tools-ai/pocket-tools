//! What this person has, encrypted, in a network with only them in it.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    time::Duration,
};

use p2panda::{
    Credentials,
    spaces::Space,
    streams::{StreamEvent, StreamFrom},
};
use p2panda_core::Hash;
use serde::{Deserialize, Serialize};
use tokio::{
    sync::{Mutex, watch},
    task::JoinHandle,
};
use tokio_stream::StreamExt;
use tool::{BundleHash, FunctionHash, HttpRequestDomain, InviteCode, OpHash, RulesHash, ToolId};

const REPLAY_TIMEOUT: Duration = Duration::from_secs(30);
const NETWORK_DATABASE: &str = "network.db";
/// p2panda can't say which spaces it has, so the id it gave is kept here.
const PERSONAL_SPACE_ID: &str = "personal-space-id";

#[derive(thiserror::Error, Debug)]
pub enum PersonalSpaceError {
    #[error("the personal space's node could not start: {0}")]
    Spawn(String),
    #[error("the personal space could not be opened: {0}")]
    Unreadable(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolRecord {
    // As the records already in personal spaces have it.
    #[serde(rename = "networkId")]
    pub tool_id: ToolId,
    /// The author's, also when the person runs it with a customization.
    pub bundle_hash: BundleHash,
}

/// What the person changed of someone else's tool, which only they see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Customization {
    /// All of its files, also those it has as the author made them.
    pub bundle: BundleHash,
    /// The author's version it was made on, from which it is brought onto the
    /// next.
    pub made_on: BundleHash,
    /// Always those of `made_on`: the rules are everyone's.
    pub rules: RulesHash,
    /// The change requests proposed from it, oldest first. A newer proposal has
    /// what they asked for in it, so it replaces those still waiting, which leave
    /// the list as it is added. One the author accepted is what it is brought
    /// onto their version from, so it stays until it is recorded on a newer
    /// `made_on`: then only those still waiting stay.
    pub proposals: Vec<OpHash>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BridgedCall {
    pub caller: ToolId,
    pub function_hash: FunctionHash,
    pub target: ToolId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Granted,
    Denied,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DecidedPermissions {
    /// A tool that is not here is undecided.
    pub permissions: HashMap<ToolId, Permission>,
    pub preferred: Option<ToolId>,
}

impl DecidedPermissions {
    /// Some may not be on this device any more.
    pub fn granted(&self) -> impl Iterator<Item = ToolId> {
        self.permissions
            .iter()
            .filter(|(_, permission)| **permission == Permission::Granted)
            .map(|(target, _)| *target)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum PersonalOp {
    SetIdentityTool {
        #[serde(rename = "network_id")]
        tool_id: ToolId,
    },
    ToolInstalled(ToolRecord),
    ToolRemoved {
        #[serde(rename = "network_id")]
        tool_id: ToolId,
    },
    GrantBridgedCallPermission(BridgedCall),
    DenyBridgedCallPermission(BridgedCall),
    SetPreferredBridgedCallTarget(BridgedCall),
    SetMicrophonePermission {
        #[serde(rename = "network_id")]
        tool_id: ToolId,
        permission: Permission,
    },
    SetHttpRequestDomainPermission {
        tool_id: ToolId,
        domain: HttpRequestDomain,
        permission: Permission,
    },
    Customized {
        tool_id: ToolId,
        customization: Customization,
    },
    CustomizationRemoved {
        tool_id: ToolId,
    },
    /// One of this person's, answered, that they no longer want listed.
    ChangeRequestDismissed {
        tool_id: ToolId,
        change_request: OpHash,
    },
    /// Answers to requests of this person's that they have looked at.
    ChangeRequestAnswersSeen {
        tool_id: ToolId,
        change_requests: Vec<OpHash>,
    },
    /// The tool was joined with it, or others invited.
    InviteCodeKnown {
        tool_id: ToolId,
        code: InviteCode,
    },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PersonalSpaceContents {
    pub tools: Vec<ToolRecord>,
    pub identity_tool_id: Option<ToolId>,
    /// By the tool that calls and the function.
    pub decided_permissions: HashMap<(ToolId, FunctionHash), DecidedPermissions>,
    pub microphone_permissions: HashMap<ToolId, Permission>,
    /// A domain that is not here is undecided.
    pub http_request_domain_permissions: HashMap<ToolId, BTreeMap<HttpRequestDomain, Permission>>,
    pub customizations: HashMap<ToolId, Customization>,
    pub dismissed_change_requests: HashMap<ToolId, HashSet<OpHash>>,
    pub seen_change_request_answers: HashMap<ToolId, HashSet<OpHash>>,
    /// Also those that were reset.
    pub tools_by_invite_code: HashMap<InviteCode, ToolId>,
    // What this device publishes is applied as it is published, and then
    // arrives like anyone's.
    applied: HashSet<Hash>,
}

impl PersonalSpaceContents {
    fn decided_permissions_mut(&mut self, call: &BridgedCall) -> &mut DecidedPermissions {
        self.decided_permissions
            .entry((call.caller, call.function_hash))
            .or_default()
    }

    /// False if it was applied already.
    fn apply(&mut self, id: Hash, op: PersonalOp) -> bool {
        if !self.applied.insert(id) {
            return false;
        }
        match op {
            PersonalOp::SetIdentityTool { tool_id } => self.identity_tool_id = Some(tool_id),
            PersonalOp::ToolInstalled(record) => {
                match self
                    .tools
                    .iter_mut()
                    .find(|installed| installed.tool_id == record.tool_id)
                {
                    Some(installed) => *installed = record,
                    None => self.tools.push(record),
                }
            }
            PersonalOp::ToolRemoved { tool_id } => {
                self.tools.retain(|installed| installed.tool_id != tool_id);
                // Installed again, it asks again.
                self.decided_permissions
                    .retain(|(caller, _), _| *caller != tool_id);
                self.microphone_permissions.remove(&tool_id);
                self.http_request_domain_permissions.remove(&tool_id);
                self.dismissed_change_requests.remove(&tool_id);
                self.seen_change_request_answers.remove(&tool_id);
                self.customizations.remove(&tool_id);
                self.tools_by_invite_code
                    .retain(|_, invited_to| *invited_to != tool_id);
            }
            PersonalOp::GrantBridgedCallPermission(call) => {
                let decided = self.decided_permissions_mut(&call);
                decided.permissions.insert(call.target, Permission::Granted);
            }
            PersonalOp::DenyBridgedCallPermission(call) => {
                let decided = self.decided_permissions_mut(&call);
                decided.permissions.insert(call.target, Permission::Denied);
            }
            PersonalOp::SetPreferredBridgedCallTarget(call) => {
                self.decided_permissions_mut(&call).preferred = Some(call.target);
            }
            PersonalOp::SetMicrophonePermission {
                tool_id,
                permission,
            } => {
                self.microphone_permissions.insert(tool_id, permission);
            }
            PersonalOp::SetHttpRequestDomainPermission {
                tool_id,
                domain,
                permission,
            } => {
                let decided = self.http_request_domain_permissions.entry(tool_id);
                decided.or_default().insert(domain, permission);
            }
            PersonalOp::Customized {
                tool_id,
                customization,
            } => {
                self.customizations.insert(tool_id, customization);
            }
            PersonalOp::CustomizationRemoved { tool_id } => {
                self.customizations.remove(&tool_id);
            }
            PersonalOp::ChangeRequestDismissed {
                tool_id,
                change_request,
            } => {
                self.dismissed_change_requests
                    .entry(tool_id)
                    .or_default()
                    .insert(change_request);
            }
            PersonalOp::ChangeRequestAnswersSeen {
                tool_id,
                change_requests,
            } => {
                self.seen_change_request_answers
                    .entry(tool_id)
                    .or_default()
                    .extend(change_requests);
            }
            PersonalOp::InviteCodeKnown { tool_id, code } => {
                self.tools_by_invite_code.insert(code, tool_id);
            }
        }
        true
    }
}

pub(crate) struct PersonalSpace {
    p2panda: p2panda::Node,
    space: Space<PersonalOp>,
    contents: watch::Sender<PersonalSpaceContents>,
    /// Held by whoever publishes until what it published is applied, so
    /// this device's own operations are applied in the order of its log.
    publishing: Mutex<()>,
    applying: JoinHandle<()>,
}

fn network_id() -> [u8; 32] {
    *blake3::hash(b"app network").as_bytes()
}

impl PersonalSpace {
    pub async fn open(credentials: Credentials, dir: &Path) -> Result<Self, PersonalSpaceError> {
        let database = dir.join(NETWORK_DATABASE);
        let building = p2panda::Node::builder()
            .network_id(network_id())
            .credentials(credentials.clone())
            .database_url(&format!("sqlite://{}?mode=rwc", database.display()));
        let p2panda = Box::pin(building.spawn())
            .await
            .map_err(|error| PersonalSpaceError::Spawn(error.to_string()))?;

        let space_id_path = dir.join(PERSONAL_SPACE_ID);
        let space_id = std::fs::read_to_string(&space_id_path)
            .ok()
            .and_then(|hex| blake3::Hash::from_hex(hex.trim()).ok());
        let newly_created = space_id.is_none();
        let (space, mut ops) = if let Some(space_id) = space_id {
            let (pending, ops) = p2panda
                .space_from::<PersonalOp>(*space_id.as_bytes(), StreamFrom::Start, None)
                .await
                .map_err(|error| PersonalSpaceError::Unreadable(error.to_string()))?;
            let space = pending
                .joined()
                .await
                .map_err(|error| PersonalSpaceError::Unreadable(error.to_string()))?;
            (space, ops)
        } else {
            let created = Box::pin(p2panda.create_space::<PersonalOp>())
                .await
                .map_err(|error| PersonalSpaceError::Unreadable(error.to_string()))?;
            std::fs::write(&space_id_path, created.0.id().to_hex().as_str())
                .map_err(|error| PersonalSpaceError::Unreadable(error.to_string()))?;
            created
        };

        let contents = watch::Sender::new(PersonalSpaceContents::default());
        let (replayed, replay_ended) = tokio::sync::oneshot::channel();
        let arriving = contents.clone();
        let applying = tokio::spawn(async move {
            let mut replayed = Some(replayed);
            while let Some(event) = ops.next().await {
                match event {
                    StreamEvent::Processed { operation, .. } => {
                        let (id, op) = (operation.id(), operation.message().clone());
                        arriving.send_if_modified(|contents| contents.apply(id, op));
                    }
                    StreamEvent::ReplayEnded => {
                        if let Some(replayed) = replayed.take() {
                            let _ = replayed.send(());
                        }
                    }
                    _ => {}
                }
            }
        });
        // A space just created has nothing to replay.
        if !newly_created {
            tokio::time::timeout(REPLAY_TIMEOUT, replay_ended)
                .await
                .map_err(|_| {
                    PersonalSpaceError::Unreadable("reading it took too long".to_string())
                })?
                .map_err(|_| {
                    PersonalSpaceError::Unreadable("it stopped while being read".to_string())
                })?;
        }
        Ok(PersonalSpace {
            p2panda,
            space,
            contents,
            publishing: Mutex::default(),
            applying,
        })
    }

    pub fn contents(&self) -> watch::Receiver<PersonalSpaceContents> {
        self.contents.subscribe()
    }

    /// Resolves once it is applied here.
    pub async fn publish(&self, op: PersonalOp) -> Result<(), PersonalSpaceError> {
        let publish_error = |error: String| PersonalSpaceError::Publish(error);
        let _one_at_a_time = self.publishing.lock().await;
        let published = self
            .space
            .publish(op.clone())
            .await
            .map_err(|error| publish_error(error.to_string()))?;
        let id = published.hash();
        published
            .await
            .map_err(|error| publish_error(error.to_string()))?;
        self.contents
            .send_if_modified(|contents| contents.apply(id, op));
        Ok(())
    }

    pub async fn close(&self) {
        self.applying.abort();
        close_connection(&self.p2panda).await;
    }
}

/// Dropping a p2panda node leaves its connection open.
async fn close_connection(node: &p2panda::Node) {
    if let Ok(endpoint) = node.endpoint()
        && let Ok(iroh_endpoint) = endpoint.endpoint().await
    {
        let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn record() -> ToolRecord {
        ToolRecord {
            tool_id: "b".repeat(64).parse().unwrap(),
            bundle_hash: "a".repeat(64).parse().unwrap(),
        }
    }

    #[test]
    fn operations_already_in_personal_spaces_are_still_read() {
        let (tool, bundle) = ("b".repeat(64), "a".repeat(64));
        let written = [
            json!({ "type": "setIdentityTool", "network_id": tool }),
            json!({ "type": "toolInstalled", "networkId": tool, "bundleHash": bundle }),
            json!({ "type": "toolRemoved", "network_id": tool }),
            json!({ "type": "setMicrophonePermission", "network_id": tool, "permission": "granted" }),
        ];
        for op in written {
            let read: PersonalOp = serde_json::from_value(op.clone()).unwrap();
            assert_eq!(serde_json::to_value(read).unwrap(), op);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_personal_space_keeps_what_was_saved_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let credentials = Credentials::generate();

        let personal_space = PersonalSpace::open(credentials.clone(), dir.path())
            .await
            .unwrap();
        personal_space
            .publish(PersonalOp::ToolInstalled(record()))
            .await
            .unwrap();
        assert_eq!(personal_space.contents().borrow().tools, vec![record()]);
        personal_space.close().await;

        let personal_space = PersonalSpace::open(credentials, dir.path()).await.unwrap();
        assert_eq!(personal_space.contents().borrow().tools, vec![record()]);
        personal_space.close().await;
    }

    #[test]
    fn the_last_customization_counts_and_removing_the_tool_drops_it() {
        let tool_id = record().tool_id;
        let customization = |bundle: &str| Customization {
            bundle: bundle.repeat(64).parse().unwrap(),
            made_on: record().bundle_hash,
            rules: "d".repeat(64).parse().unwrap(),
            proposals: vec!["f".repeat(64).parse().unwrap()],
        };
        let mut personal = PersonalSpaceContents::default();
        let mut then = |said: &str, op| {
            personal.apply(Hash::digest(said), op);
            personal.customizations.get(&tool_id).cloned()
        };
        then("installed", PersonalOp::ToolInstalled(record()));
        for bundle in ["c", "e"] {
            let customized = PersonalOp::Customized {
                tool_id,
                customization: customization(bundle),
            };
            assert_eq!(then(bundle, customized), Some(customization(bundle)));
        }
        let removed = PersonalOp::CustomizationRemoved { tool_id };
        assert_eq!(then("removed", removed), None);
        let customized = PersonalOp::Customized {
            tool_id,
            customization: customization("c"),
        };
        then("again", customized);
        assert_eq!(then("gone", PersonalOp::ToolRemoved { tool_id }), None);
    }

    #[test]
    fn an_operation_that_arrives_again_changes_nothing() {
        let installed = Hash::digest(b"installed");
        let tool_id = record().tool_id;
        let mut personal = PersonalSpaceContents::default();
        assert!(personal.apply(installed, PersonalOp::ToolInstalled(record())));
        assert!(personal.apply(
            Hash::digest(b"removed"),
            PersonalOp::ToolRemoved { tool_id }
        ));
        assert!(!personal.apply(installed, PersonalOp::ToolInstalled(record())));
        assert!(personal.tools.is_empty());
    }
}

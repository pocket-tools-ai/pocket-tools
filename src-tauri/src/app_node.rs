//! The app's own node, running as long as the app does. It holds the
//! personal space: what this person has, encrypted, with only them in it.

use std::{
    collections::{HashMap, HashSet},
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
use tool::{BundleHash, McpHash, NetworkId, RulesHash, ViewHash};

const REPLAY_TIMEOUT: Duration = Duration::from_secs(30);
const NETWORK_DATABASE: &str = "network.db";
/// Holds the id p2panda gave the personal space when it was created; p2panda
/// can join a space it has, but can't say which ones it has.
const PERSONAL_SPACE_ID: &str = "personal-space-id";

#[derive(thiserror::Error, Debug)]
pub enum AppNodeError {
    #[error("the app's node could not start: {0}")]
    Spawn(String),
    #[error("the personal space could not be opened: {0}")]
    PersonalSpace(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
}

/// Enough for any of the person's devices to fetch the tool's bundle by
/// its hash and join the network its data lives in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolRecord {
    /// Named after its genesis, the same whatever version it runs. A tool
    /// and its network are one: written as hex, this is the tool's id.
    pub network_id: NetworkId,
    /// The version of its author's that the tool runs, which this person's
    /// own view or mcp may stand on.
    pub bundle_hash: BundleHash,
}

/// A part of a tool, its view or its mcp, that this person made theirs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnPart<H> {
    pub hash: H,
    /// The rules it was made for: under others it could misread what is
    /// written, or write what is refused.
    pub rules: RulesHash,
    /// The author's version it was made from.
    pub based_on: BundleHash,
    /// What the person asked for, in their words, for the coding agent to go
    /// by when it brings this onto another version.
    pub asked: Vec<String>,
}

/// The parts of a tool this person made theirs: the author's in place of
/// each that is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnParts {
    pub view: Option<OwnPart<ViewHash>>,
    pub mcp: Option<OwnPart<McpHash>>,
}

/// What can be published in the personal space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PersonalOp {
    ToolInstalled(ToolRecord),
    ToolRemoved {
        network_id: NetworkId,
    },
    UseView {
        network_id: NetworkId,
        view: OwnPart<ViewHash>,
    },
    UseOfficialView {
        network_id: NetworkId,
    },
    UseMcp {
        network_id: NetworkId,
        mcp: OwnPart<McpHash>,
    },
    UseOfficialMcp {
        network_id: NetworkId,
    },
}

/// What the personal space holds, after every operation so far.
#[derive(Clone, Debug, Default)]
pub struct Personal {
    /// What a tool is called lives in its files, which can change.
    pub tools: Vec<ToolRecord>,
    pub own: HashMap<NetworkId, OwnParts>,
    // What this device publishes is applied as it is published, and then
    // arrives like anyone's.
    applied: HashSet<Hash>,
}

impl Personal {
    /// Says whether anything was applied: an operation is, once.
    fn apply(&mut self, id: Hash, op: PersonalOp) -> bool {
        if !self.applied.insert(id) {
            return false;
        }
        match op {
            PersonalOp::ToolInstalled(record) => {
                match self
                    .tools
                    .iter_mut()
                    .find(|installed| installed.network_id == record.network_id)
                {
                    Some(installed) => *installed = record,
                    None => self.tools.push(record),
                }
            }
            PersonalOp::ToolRemoved { network_id } => {
                self.tools
                    .retain(|installed| installed.network_id != network_id);
                self.own.remove(&network_id);
            }
            PersonalOp::UseView { network_id, view } => {
                self.own.entry(network_id).or_default().view = Some(view);
            }
            PersonalOp::UseOfficialView { network_id } => {
                self.own.entry(network_id).or_default().view = None;
            }
            PersonalOp::UseMcp { network_id, mcp } => {
                self.own.entry(network_id).or_default().mcp = Some(mcp);
            }
            PersonalOp::UseOfficialMcp { network_id } => {
                self.own.entry(network_id).or_default().mcp = None;
            }
        }
        true
    }
}

pub struct AppNode {
    p2panda: p2panda::Node,
    personal_space: Space<PersonalOp>,
    personal: watch::Sender<Personal>,
    /// Held by whoever publishes until what it published is applied, so
    /// this device's own operations are applied in the order of its log.
    publishing: Mutex<()>,
    applying: JoinHandle<()>,
}

/// The network every device of the app is in.
fn network_id() -> [u8; 32] {
    *blake3::hash(b"app network").as_bytes()
}

impl AppNode {
    /// `dir` holds the node's database.
    pub async fn open(credentials: Credentials, dir: &Path) -> Result<Self, AppNodeError> {
        let database = dir.join(NETWORK_DATABASE);
        let p2panda = p2panda::Node::builder()
            .network_id(network_id())
            .credentials(credentials.clone())
            .database_url(&format!("sqlite://{}?mode=rwc", database.display()))
            .spawn()
            .await
            .map_err(|error| AppNodeError::Spawn(error.to_string()))?;

        let space_id_path = dir.join(PERSONAL_SPACE_ID);
        let space_id = std::fs::read_to_string(&space_id_path)
            .ok()
            .and_then(|hex| blake3::Hash::from_hex(hex.trim()).ok());
        let newly_created = space_id.is_none();
        let (personal_space, mut ops) = if let Some(space_id) = space_id {
            let (pending, ops) = p2panda
                .space_from::<PersonalOp>(*space_id.as_bytes(), StreamFrom::Start, None)
                .await
                .map_err(|error| AppNodeError::PersonalSpace(error.to_string()))?;
            let space = pending
                .joined()
                .await
                .map_err(|error| AppNodeError::PersonalSpace(error.to_string()))?;
            (space, ops)
        } else {
            let created = p2panda
                .create_space::<PersonalOp>()
                .await
                .map_err(|error| AppNodeError::PersonalSpace(error.to_string()))?;
            std::fs::write(&space_id_path, created.0.id().to_hex().as_str())
                .map_err(|error| AppNodeError::PersonalSpace(error.to_string()))?;
            created
        };

        let personal = watch::Sender::new(Personal::default());
        let (replayed, replay_ended) = tokio::sync::oneshot::channel();
        let arriving = personal.clone();
        let applying = tokio::spawn(async move {
            let mut replayed = Some(replayed);
            while let Some(event) = ops.next().await {
                match event {
                    StreamEvent::Processed { operation, .. } => {
                        let (id, op) = (operation.id(), operation.message().clone());
                        arriving.send_if_modified(|personal| personal.apply(id, op));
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
                .map_err(|_| AppNodeError::PersonalSpace("reading it took too long".to_string()))?
                .map_err(|_| {
                    AppNodeError::PersonalSpace("it stopped while being read".to_string())
                })?;
        }
        Ok(AppNode {
            p2panda,
            personal_space,
            personal,
            publishing: Mutex::default(),
            applying,
        })
    }

    pub fn personal(&self) -> watch::Receiver<Personal> {
        self.personal.subscribe()
    }

    /// Resolves once the operation is applied here, so whoever reads the
    /// personal space right after sees it.
    pub async fn publish(&self, op: PersonalOp) -> Result<(), AppNodeError> {
        let publish_error = |error: String| AppNodeError::Publish(error);
        let _one_at_a_time = self.publishing.lock().await;
        let published = self
            .personal_space
            .publish(op.clone())
            .await
            .map_err(|error| publish_error(error.to_string()))?;
        let id = published.hash();
        published
            .await
            .map_err(|error| publish_error(error.to_string()))?;
        self.personal
            .send_if_modified(|personal| personal.apply(id, op));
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
    use super::*;

    fn record() -> ToolRecord {
        ToolRecord {
            network_id: "b".repeat(64).parse().unwrap(),
            bundle_hash: "a".repeat(64).parse().unwrap(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_personal_space_keeps_what_was_saved_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let credentials = Credentials::generate();

        let node = AppNode::open(credentials.clone(), dir.path())
            .await
            .unwrap();
        node.publish(PersonalOp::ToolInstalled(record()))
            .await
            .unwrap();
        // There as soon as it is published.
        assert_eq!(node.personal().borrow().tools, vec![record()]);
        let network_id = record().network_id;
        let view = OwnPart {
            hash: "c".repeat(64).parse().unwrap(),
            rules: "d".repeat(64).parse().unwrap(),
            based_on: record().bundle_hash,
            asked: vec!["Fes-la verda".to_string()],
        };
        node.publish(PersonalOp::UseView {
            network_id,
            view: view.clone(),
        })
        .await
        .unwrap();
        node.close().await;

        // Reopened, everything is there before anyone asks.
        let node = AppNode::open(credentials, dir.path()).await.unwrap();
        assert_eq!(node.personal().borrow().tools, vec![record()]);
        let own = node.personal().borrow().own[&network_id].clone();
        assert_eq!((own.view, own.mcp), (Some(view), None));
        node.close().await;
    }

    #[test]
    fn each_part_is_ones_own_apart_from_the_other() {
        let network_id = record().network_id;
        let part = |hash: &str| OwnPart {
            hash: hash.repeat(64).parse().unwrap(),
            rules: "d".repeat(64).parse().unwrap(),
            based_on: record().bundle_hash,
            asked: Vec::new(),
        };
        let mut personal = Personal::default();
        let mut then = |op| {
            let id = Hash::digest(serde_json::to_vec(&op).unwrap());
            personal.apply(id, op);
            personal.own.get(&network_id).cloned().unwrap_or_default()
        };
        then(PersonalOp::ToolInstalled(record()));
        let mcp = OwnPart {
            hash: "e".repeat(64).parse().unwrap(),
            rules: "d".repeat(64).parse().unwrap(),
            based_on: record().bundle_hash,
            asked: Vec::new(),
        };
        then(PersonalOp::UseMcp {
            network_id,
            mcp: mcp.clone(),
        });
        // The last one said is the one used.
        for hash in ["a", "b"] {
            let view = part(hash);
            let own = then(PersonalOp::UseView {
                network_id,
                view: view.clone(),
            });
            assert_eq!((own.view, own.mcp), (Some(view), Some(mcp.clone())));
        }
        let own = then(PersonalOp::UseOfficialView { network_id });
        assert_eq!((own.view, own.mcp), (None, Some(mcp)));
        // A tool installed again begins as its author has it.
        assert_eq!(
            then(PersonalOp::ToolRemoved { network_id }),
            OwnParts::default()
        );
    }

    #[test]
    fn an_operation_that_arrives_again_changes_nothing() {
        let installed = Hash::digest(b"installed");
        let network_id = record().network_id;
        let mut personal = Personal::default();
        assert!(personal.apply(installed, PersonalOp::ToolInstalled(record())));
        assert!(personal.apply(
            Hash::digest(b"removed"),
            PersonalOp::ToolRemoved { network_id }
        ));
        // This device's own, back from the personal space after the tool
        // went.
        assert!(!personal.apply(installed, PersonalOp::ToolInstalled(record())));
        assert!(personal.tools.is_empty());
    }
}

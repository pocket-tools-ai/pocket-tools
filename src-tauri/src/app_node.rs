//! The app's own node, running as long as the app does. It holds the
//! personal space: what this person has, encrypted, with only them in it.

use std::{path::Path, sync::Arc, time::Duration};

use p2panda::{
    Credentials,
    spaces::Space,
    streams::{StreamEvent, StreamFrom},
};
use serde::{Deserialize, Serialize};
use tokio::{sync::watch, task::JoinHandle};
use tokio_stream::StreamExt;

use iroh_blobs::BlobsProtocol;
use tool::{BundleError, Tool};
use tool_repository::{PeerLimits, ToolRepository, provider_events};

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
    #[error("the app's node could not be reached: {0}")]
    Endpoint(String),
}

/// A tool on this device: exactly which files it has, by the hash of their
/// zip, and the network its data lives in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub tool_id: String,
    pub bundle_hash: String,
    pub network_id: String,
}

impl Installation {
    pub fn of(tool_id: &str, tool: &Tool) -> Result<Self, BundleError> {
        Ok(Installation {
            tool_id: tool_id.to_string(),
            bundle_hash: blake3::hash(&tool.bundle().to_zip()?).to_hex().to_string(),
            network_id: tool.network_id().to_hex().to_string(),
        })
    }
}

/// What can be published in the personal space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PersonalOp {
    /// Also published when a tool's files change, replacing what it held.
    ToolInstalled(Installation),
    ToolRemoved {
        tool_id: String,
    },
}

/// What the personal space holds, after every operation so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Personal {
    /// What a tool is called lives in its files, which can change.
    pub tools: Vec<Installation>,
}

impl Personal {
    fn apply(&mut self, op: PersonalOp) {
        match op {
            PersonalOp::ToolInstalled(installation) => {
                match self
                    .tools
                    .iter_mut()
                    .find(|installed| installed.tool_id == installation.tool_id)
                {
                    Some(installed) => *installed = installation,
                    None => self.tools.push(installation),
                }
            }
            PersonalOp::ToolRemoved { tool_id } => {
                self.tools.retain(|installed| installed.tool_id != tool_id)
            }
        }
    }
}

pub struct AppNode {
    p2panda: p2panda::Node,
    personal_space: Space<PersonalOp>,
    personal: watch::Receiver<Personal>,
    applying: JoinHandle<()>,
}

/// The network every device of the app is in.
fn network_id() -> [u8; 32] {
    *blake3::hash(b"app network").as_bytes()
}

impl AppNode {
    /// `dir` holds the node's database. The node also serves the tools
    /// `repository` keeps to other devices.
    pub async fn open(
        credentials: Credentials,
        dir: &Path,
        repository: Arc<ToolRepository>,
    ) -> Result<Self, AppNodeError> {
        let database = dir.join(NETWORK_DATABASE);
        let p2panda = p2panda::Node::builder()
            .network_id(network_id())
            .credentials(credentials.clone())
            .database_url(&format!("sqlite://{}?mode=rwc", database.display()))
            .spawn()
            .await
            .map_err(|error| AppNodeError::Spawn(error.to_string()))?;
        let blobs = BlobsProtocol::new(
            repository.blobs(),
            Some(provider_events(repository.clone(), PeerLimits::default())),
        );
        p2panda
            .endpoint()
            .map_err(|error| AppNodeError::Spawn(error.to_string()))?
            .accept(iroh_blobs::ALPN, blobs)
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

        let (sender, personal) = watch::channel(Personal::default());
        let (replayed, replay_ended) = tokio::sync::oneshot::channel();
        let applying = tokio::spawn(async move {
            let mut replayed = Some(replayed);
            while let Some(event) = ops.next().await {
                match event {
                    StreamEvent::Processed { operation, .. } => {
                        let op = operation.message().clone();
                        sender.send_modify(|personal| personal.apply(op));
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
            applying,
        })
    }

    /// The iroh endpoint this device is known by, which fetches and pushes
    /// tools too.
    pub async fn endpoint(&self) -> Result<iroh::Endpoint, AppNodeError> {
        self.p2panda
            .endpoint()
            .map_err(|error| AppNodeError::Endpoint(error.to_string()))?
            .endpoint()
            .await
            .map_err(|error| AppNodeError::Endpoint(error.to_string()))
    }

    pub fn personal(&self) -> watch::Receiver<Personal> {
        self.personal.clone()
    }

    pub async fn publish(&self, op: PersonalOp) -> Result<(), AppNodeError> {
        self.personal_space
            .publish(op)
            .await
            .map_err(|error| AppNodeError::Publish(error.to_string()))?;
        Ok(())
    }

    /// Records the tool as it now is on this device.
    pub async fn record_installed(&self, tool_id: &str, tool: &Tool) -> Result<(), AppNodeError> {
        let installation = Installation::of(tool_id, tool)
            .map_err(|error| AppNodeError::Publish(error.to_string()))?;
        self.publish(PersonalOp::ToolInstalled(installation)).await
    }

    pub async fn close(&self) {
        self.applying.abort();
        tool_node::close_connection(&self.p2panda).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repository(dir: &Path) -> Arc<ToolRepository> {
        ToolRepository::open(&dir.join("repository"), tool_repository::Policy::default())
            .await
            .unwrap()
    }

    async fn until(personal: &mut watch::Receiver<Personal>, done: impl Fn(&Personal) -> bool) {
        tokio::time::timeout(Duration::from_secs(10), personal.wait_for(done))
            .await
            .expect("the personal space changed in time")
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_personal_space_keeps_what_was_saved_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let credentials = Credentials::generate();
        let installation = Installation {
            tool_id: "compra".to_string(),
            bundle_hash: "a".repeat(64),
            network_id: "b".repeat(64),
        };
        // One store per process, as in the app.
        let repository = repository(dir.path()).await;

        let node = AppNode::open(credentials.clone(), dir.path(), repository.clone())
            .await
            .unwrap();
        node.publish(PersonalOp::ToolInstalled(installation.clone()))
            .await
            .unwrap();
        let mut personal = node.personal();
        until(&mut personal, |personal| !personal.tools.is_empty()).await;
        node.close().await;

        // Reopened, everything is there before anyone asks.
        let node = AppNode::open(credentials, dir.path(), repository)
            .await
            .unwrap();
        let personal = node.personal();
        assert_eq!(
            *personal.borrow(),
            Personal {
                tools: vec![installation],
            }
        );
        node.close().await;
    }
}

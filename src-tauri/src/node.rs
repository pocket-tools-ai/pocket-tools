//! The app's own node, running as long as the app does. It holds the
//! personal space: what this person has, encrypted, with only them in it.

use std::{path::Path, time::Duration};

use p2panda::{
    Credentials,
    spaces::Space,
    streams::{StreamEvent, StreamFrom},
};
use serde::{Deserialize, Serialize};
use tokio::{sync::watch, task::JoinHandle};
use tokio_stream::StreamExt;

use crate::{profile::Profile, tools::InstalledTool};

const REPLAY_TIMEOUT: Duration = Duration::from_secs(30);
const NETWORK_DATABASE: &str = "network.db";
/// Written once the personal space exists: p2panda can join a space it has,
/// but can't say whether it has one.
const PERSONAL_SPACE_CREATED: &str = "personal-space-created";

#[derive(thiserror::Error, Debug)]
pub enum NodeError {
    #[error("the app's node could not start: {0}")]
    Spawn(String),
    #[error("the personal space could not be opened: {0}")]
    PersonalSpace(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
}

/// What can be published in the personal space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PersonalOp {
    ProfileSet { profile: Profile },
    ToolInstalled { tool: InstalledTool },
    ToolRemoved { tool_id: String },
}

/// What the personal space holds, after every operation so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Personal {
    pub profile: Option<Profile>,
    pub tools: Vec<InstalledTool>,
}

impl Personal {
    fn apply(&mut self, op: PersonalOp) {
        match op {
            PersonalOp::ProfileSet { profile } => self.profile = Some(profile),
            PersonalOp::ToolInstalled { tool } => {
                self.tools.retain(|installed| installed.id != tool.id);
                self.tools.push(tool);
            }
            PersonalOp::ToolRemoved { tool_id } => {
                self.tools.retain(|installed| installed.id != tool_id)
            }
        }
    }
}

pub struct Node {
    p2panda: p2panda::Node,
    personal_space: Space<PersonalOp>,
    personal: watch::Receiver<Personal>,
    applying: JoinHandle<()>,
    pool: sqlx::SqlitePool,
}

/// The network every device of the app is in.
fn network_id() -> [u8; 32] {
    *blake3::hash(b"app network").as_bytes()
}

/// Only this person's key leads to their personal space.
fn personal_space_id(credentials: &Credentials) -> [u8; 32] {
    *blake3::keyed_hash(
        blake3::hash(b"personal space").as_bytes(),
        credentials.verifying_key().as_bytes(),
    )
    .as_bytes()
}

impl Node {
    /// `dir` holds the node's database, encrypted with `database_key`.
    pub async fn open(
        credentials: Credentials,
        dir: &Path,
        database_key: &[u8; 32],
    ) -> Result<Self, NodeError> {
        let pool = tool_node::open_p2panda_database(&dir.join(NETWORK_DATABASE), database_key)
            .await
            .map_err(|error| NodeError::Spawn(error.to_string()))?;
        let builder = p2panda::Node::builder()
            .network_id(network_id())
            .credentials(credentials.clone())
            .database_pool(pool.clone());
        let p2panda = builder
            .spawn()
            .await
            .map_err(|error| NodeError::Spawn(error.to_string()))?;

        let space_id = personal_space_id(&credentials);
        let created_marker = dir.join(PERSONAL_SPACE_CREATED);
        let newly_created = !created_marker.exists();
        let (personal_space, mut ops) = if !newly_created {
            let (pending, ops) = p2panda
                .space_from::<PersonalOp>(space_id, StreamFrom::Start, None)
                .await
                .map_err(|error| NodeError::PersonalSpace(error.to_string()))?;
            let space = pending
                .joined()
                .await
                .map_err(|error| NodeError::PersonalSpace(error.to_string()))?;
            (space, ops)
        } else {
            let created = p2panda
                .create_space_with_id::<PersonalOp>(space_id)
                .await
                .map_err(|error| NodeError::PersonalSpace(error.to_string()))?;
            std::fs::write(&created_marker, b"")
                .map_err(|error| NodeError::PersonalSpace(error.to_string()))?;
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
                .map_err(|_| NodeError::PersonalSpace("reading it took too long".to_string()))?
                .map_err(|_| NodeError::PersonalSpace("it stopped while being read".to_string()))?;
        }
        Ok(Node {
            p2panda,
            personal_space,
            personal,
            applying,
            pool,
        })
    }

    pub fn personal(&self) -> watch::Receiver<Personal> {
        self.personal.clone()
    }

    pub async fn publish(&self, op: PersonalOp) -> Result<(), NodeError> {
        self.personal_space
            .publish(op)
            .await
            .map_err(|error| NodeError::Publish(error.to_string()))?;
        Ok(())
    }

    pub async fn close(&self) {
        self.applying.abort();
        // Dropping the node leaves its connection open, so close it here.
        if let Ok(endpoint) = self.p2panda.endpoint()
            && let Ok(iroh_endpoint) = endpoint.endpoint().await
        {
            let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
        }
        // Its worker threads would otherwise outlive the node, still holding
        // the encrypted database when the process exits.
        self.pool.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let key = [7u8; 32];
        let profile = Profile {
            name: "Marta".to_string(),
            avatar_blob_hash: None,
        };
        let tool = InstalledTool {
            id: "compra".to_string(),
            name: "Compra".to_string(),
        };

        let node = Node::open(credentials.clone(), dir.path(), &key)
            .await
            .unwrap();
        node.publish(PersonalOp::ProfileSet {
            profile: profile.clone(),
        })
        .await
        .unwrap();
        node.publish(PersonalOp::ToolInstalled { tool: tool.clone() })
            .await
            .unwrap();
        let mut personal = node.personal();
        until(&mut personal, |personal| !personal.tools.is_empty()).await;
        node.close().await;

        // Reopened, everything is there before anyone asks.
        let node = Node::open(credentials, dir.path(), &key).await.unwrap();
        let personal = node.personal();
        assert_eq!(
            *personal.borrow(),
            Personal {
                profile: Some(profile),
                tools: vec![tool],
            }
        );
        node.close().await;
    }
}

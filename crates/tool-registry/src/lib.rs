//! Tool topics: where each tool's versions are published and where anyone
//! can suggest a change to it.
//!
//! Every tool has one public topic in the registry network, named by its
//! key, `<owner>.<nonce>`. Its rules are themselves a tool, shipped inside
//! the app (`registry/`), so they run through the same pipeline as every
//! tool's: only the owner the key names may describe the tool and publish
//! its versions; anyone may send a change request.

mod key;
mod state;

use std::{collections::BTreeMap, path::Path, sync::Arc, time::Duration};

pub use key::{NotAToolKey, ToolKey};
use serde_json::{Value, json};
pub use state::{ChangeRequest, ClonedFrom, Description, Migration, ToolState, Version};
use tool::{Tool, ToolBundle};
pub use tool_node::SnapshotTopic;
use tool_node::{Credentials, ToolNode, ToolNodeError, TopicId};

/// The registry's own topic type.
const TOOL_TOPIC: &str = "tool";

const REGISTRY_FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("../registry/manifest.json")),
    ("icon.svg", include_str!("../registry/icon.svg")),
    ("index.html", include_str!("../registry/index.html")),
    (
        "topics/tool/topic.json",
        include_str!("../registry/topics/tool/topic.json"),
    ),
    (
        "topics/tool/ops/description/schema.json",
        include_str!("../registry/topics/tool/ops/description/schema.json"),
    ),
    (
        "topics/tool/ops/description/validate.js",
        include_str!("../registry/topics/tool/ops/description/validate.js"),
    ),
    (
        "topics/tool/ops/version/schema.json",
        include_str!("../registry/topics/tool/ops/version/schema.json"),
    ),
    (
        "topics/tool/ops/version/validate.js",
        include_str!("../registry/topics/tool/ops/version/validate.js"),
    ),
    (
        "topics/tool/ops/change-request/schema.json",
        include_str!("../registry/topics/tool/ops/change-request/schema.json"),
    ),
    (
        "topics/tool/ops/change-request/validate.js",
        include_str!("../registry/topics/tool/ops/change-request/validate.js"),
    ),
];

/// The registry's rules, compiled. The same on every device: changing them
/// moves every tool topic to another network.
pub fn registry_tool() -> Tool {
    let files: BTreeMap<String, Vec<u8>> = REGISTRY_FILES
        .iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    ToolBundle::new(files)
        .expect("the registry's paths are plain")
        .compile()
        .expect("the registry's rules compile")
}

#[derive(thiserror::Error, Debug)]
pub enum RegistryError {
    #[error(transparent)]
    Node(#[from] ToolNodeError),
    #[error(transparent)]
    Store(#[from] tool_node::NodeError),
    #[error("only {0}'s owner may do that")]
    NotTheOwner(ToolKey),
    #[error("nothing about tool {0} has arrived yet")]
    NotFound(ToolKey),
}

/// The registry network on this device: running as long as the app does, so
/// new versions arrive without opening the tool.
pub struct Registry {
    node: ToolNode,
}

impl Registry {
    /// `dir` holds the registry's databases.
    pub async fn open(credentials: Credentials, dir: &Path) -> Result<Self, RegistryError> {
        let node = ToolNode::open(Arc::new(registry_tool()), credentials, dir).await?;
        Ok(Registry { node })
    }

    /// Reaches the registry's mailbox too, so tool topics arrive while their
    /// owner is away.
    pub async fn connect_mailbox(&self, url: &str) {
        self.node.connect_mailbox(url).await;
    }

    /// The node underneath, to reach mailboxes or publish by hand.
    pub fn node(&self) -> &ToolNode {
        &self.node
    }

    /// This device's key, which owns the tools it creates.
    pub fn author(&self) -> String {
        self.node.author()
    }

    /// A new tool owned by this device.
    pub fn new_key(&self) -> ToolKey {
        ToolKey::generate(&self.author())
    }

    /// Syncs the tool's topic from now on.
    pub async fn follow(&self, key: &ToolKey) -> Result<TopicId, RegistryError> {
        Ok(self.node.topic(TOOL_TOPIC, &key.to_string()).await?.id)
    }

    /// The tool as this device knows it now.
    pub async fn state(&self, key: &ToolKey) -> Result<ToolState, RegistryError> {
        let topic = self.follow(key).await?;
        Ok(ToolState::read(key, &self.node.store().logs(&topic)?))
    }

    /// Resolves once the tool has a description and a version, or after
    /// `timeout`.
    pub async fn wait_for_version(
        &self,
        key: &ToolKey,
        timeout: Duration,
    ) -> Result<ToolState, RegistryError> {
        let topic = self.follow(key).await?;
        let mut logs = std::pin::pin!(self.node.store().watch_logs(&topic));
        let found = tokio::time::timeout(timeout, async {
            use tokio_stream::StreamExt;
            while logs.next().await.is_some() {
                let state = ToolState::read(key, &self.node.store().logs(&topic)?);
                if state.latest_version().is_some() {
                    return Ok::<_, RegistryError>(Some(state));
                }
            }
            Ok(None)
        })
        .await;
        match found {
            Ok(Ok(Some(state))) => Ok(state),
            Ok(Err(error)) => Err(error),
            _ => Err(RegistryError::NotFound(key.clone())),
        }
    }

    /// Calls `changed` each time something arrives in the tool's topic.
    pub async fn watch(
        &self,
        key: &ToolKey,
    ) -> Result<impl futures::Stream<Item = ToolState> + Send + use<>, RegistryError> {
        use tokio_stream::StreamExt;
        let topic = self.follow(key).await?;
        let store = self.node.store().clone();
        let key = key.clone();
        Ok(store.watch_logs(&topic).filter_map(move |_| {
            store
                .logs(&topic)
                .ok()
                .map(|logs| ToolState::read(&key, &logs))
        }))
    }

    pub async fn describe(
        &self,
        key: &ToolKey,
        description: &Description,
    ) -> Result<String, RegistryError> {
        self.require_owner(key)?;
        self.publish(
            key,
            "description",
            serde_json::to_value(description).expect("plain"),
        )
        .await
    }

    pub async fn publish_version(
        &self,
        key: &ToolKey,
        version: &Version,
    ) -> Result<String, RegistryError> {
        self.require_owner(key)?;
        self.publish(key, "version", version.payload()).await
    }

    /// Suggests `bundle` to the tool's owner, built on the version `based_on`.
    pub async fn request_change(
        &self,
        key: &ToolKey,
        bundle: &str,
        rules: &str,
        based_on: &str,
        summary: &str,
    ) -> Result<String, RegistryError> {
        let summary: String = summary.trim().chars().take(500).collect();
        let summary = if summary.is_empty() {
            "(no summary)".to_string()
        } else {
            summary
        };
        self.publish(
            key,
            "change-request",
            json!({ "bundle": bundle, "rules": rules, "basedOn": based_on, "summary": summary }),
        )
        .await
    }

    async fn publish(
        &self,
        key: &ToolKey,
        op_type: &str,
        payload: Value,
    ) -> Result<String, RegistryError> {
        let topic = self.follow(key).await?;
        Ok(self.node.publish(&topic, op_type, payload).await?)
    }

    fn require_owner(&self, key: &ToolKey) -> Result<(), RegistryError> {
        if key.owner() == self.author() {
            Ok(())
        } else {
            Err(RegistryError::NotTheOwner(key.clone()))
        }
    }

    pub async fn close(&self) {
        self.node.close().await;
    }
}

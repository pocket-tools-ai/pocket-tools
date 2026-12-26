//! The identity tool: who the person is, in a tool of their own that the app
//! makes for them. It is one more tool to the others, which ask it with a
//! bridged call; only here is it known to be special. See
//! `docs/identity.md`.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tool::{
    FunctionHash, NetworkId, Op, Tool, ToolBundle, TopicId, api::Base64, functions::ToolFunction,
};
use tool_node::{SpaceTopic, ToolNode, ToolNodeError};
use tool_store::Topic;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{BridgedCall, Permission, PersonalOp};

const IDENTITY_FUNCTION_NAME: &str = "identity";
const IDENTITY_TOPIC_TYPE: &str = "identity";
const SET_IDENTITY_OP_TYPE: &str = "set-identity";

/// The app's first screen waits for the name.
const NAME_WAIT: Duration = Duration::from_secs(5);

/// What becomes of the person's picture as they save who they are. A picture
/// that could not be read is left as it was, not lost.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AvatarChange {
    LeftAsItWas,
    Removed,
    #[serde(rename_all = "camelCase")]
    Replaced {
        jpeg_base64: String,
    },
}

/// A tool that asked who the person is, and what they said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPermission {
    pub tool_id: NetworkId,
    pub permission: Permission,
}

impl ToolsRuntime {
    /// Makes the identity tool the first time, with this device as its author.
    /// From then on it is the person's: it stays as they have it, whatever
    /// files a later version of the app carries.
    pub async fn create_identity_tool_once(
        &self,
        files: ToolBundle,
    ) -> Result<(), ToolsRuntimeError> {
        if let Some(tool_id) = self.identity_tool_id()
            && self.find_tool_record(tool_id).is_some()
        {
            return Ok(());
        }
        let new_tool = self
            .check_new_tool(self.add_genesis_by_this_device(files)?)
            .await?;
        let _changing = self.changing.lock().await;
        // Said before it is installed: stopped in between, the next start
        // makes another, where the other way round this one would be left
        // among the person's tools.
        self.personal_space
            .publish(PersonalOp::SetIdentityTool {
                network_id: new_tool.network_id(),
            })
            .await?;
        self.publish_first_version_and_install(Arc::new(new_tool))
            .await?;
        Ok(())
    }

    pub async fn save_identity(
        &self,
        name: &str,
        avatar: AvatarChange,
    ) -> Result<(), ToolsRuntimeError> {
        // One at a time: two first ones would each start a private topic.
        let _changing = self.changing.lock().await;
        let tool_id = self.identity_tool_id().ok_or_else(|| {
            ToolsRuntimeError::Refused("there is no identity tool to save it in".to_string())
        })?;
        let tool = self.get(tool_id).await?;
        self.with_node(tool, async |node| {
            let private_topic = private_topic_of_identity(node).await?;
            let avatar = match avatar {
                AvatarChange::LeftAsItWas => {
                    let saved = node.own_last_op(&private_topic.id())?;
                    saved.and_then(|op| op.written.blobs.first().copied())
                }
                AvatarChange::Removed => None,
                AvatarChange::Replaced { jpeg_base64 } => {
                    let Base64(jpeg) = serde_json::from_value(json!(jpeg_base64))
                        .map_err(|error| ToolsRuntimeError::Refused(error.to_string()))?;
                    let topic = Some(private_topic.id());
                    let blob = node.store_blob(jpeg, "image/jpeg", topic).await?;
                    // What is saved must never name a picture the device could
                    // lose.
                    self.blobs.persist().await?;
                    Some(blob)
                }
            };
            private_topic
                .publish(
                    SET_IDENTITY_OP_TYPE,
                    json!({ "name": name }),
                    avatar.into_iter().collect(),
                )
                .await?;
            Ok(())
        })
        .await?
    }

    /// The name the person goes by, empty until they say it, or nothing where
    /// there never was an identity tool. Without their picture, which takes
    /// being in the private topic again.
    pub async fn identity_name(&self) -> Result<Option<String>, ToolsRuntimeError> {
        let Some(tool_id) = self.identity_tool_id() else {
            return Ok(None);
        };
        // Known without opening its node: too slow a first start would go on
        // without asking them.
        let dir = self.data_folder.network_dir(tool_id)?;
        if tool_node::subscribed_topics_in(&dir).is_ok_and(|topics| topics.is_empty()) {
            return Ok(Some(String::new()));
        }
        let tool = self.get(tool_id).await?;
        let deadline = Instant::now() + NAME_WAIT;
        let saved = self
            .with_node_by(deadline, tool, async |node| saved_identity(node))
            .await?
            .ok_or_else(|| {
                ToolsRuntimeError::Refused("the identity tool took too long to open".to_string())
            })??;
        let name =
            saved.and_then(|op| Some(op.written.payload["name"].as_str()?.trim().to_string()));
        Ok(Some(name.unwrap_or_default()))
    }

    pub async fn identity_avatar_jpeg(&self) -> Result<Option<Base64>, ToolsRuntimeError> {
        let Some(tool_id) = self.identity_tool_id() else {
            return Ok(None);
        };
        let tool = self.get(tool_id).await?;
        self.with_node(tool, async |node| {
            let saved = saved_identity(node)?;
            let Some(blob) = saved.and_then(|op| op.written.blobs.first().copied()) else {
                return Ok(None);
            };
            let shown = node.read_blob(&blob).await?;
            Ok(shown.map(|shown| Base64(shown.bytes)))
        })
        .await?
    }

    pub async fn identity_permissions(&self) -> Result<Vec<IdentityPermission>, ToolsRuntimeError> {
        let Some(identity_tool) = self.identity_tool_id() else {
            return Ok(Vec::new());
        };
        let function_hash = self.identity_function_hash(identity_tool).await?;
        let personal = self.personal_space.contents();
        let decided = &personal.borrow().decided_permissions;
        let permission_of = |tool_id| {
            let permissions = &decided.get(&(tool_id, function_hash))?.permissions;
            permissions.get(&identity_tool).copied()
        };
        let tool_ids = self
            .tool_records()
            .into_iter()
            .map(|record| record.network_id);
        Ok(tool_ids
            .filter_map(|tool_id| {
                let permission = permission_of(tool_id)?;
                Some(IdentityPermission {
                    tool_id,
                    permission,
                })
            })
            .collect())
    }

    pub async fn set_identity_permission(
        &self,
        IdentityPermission {
            tool_id,
            permission,
        }: IdentityPermission,
    ) -> Result<(), ToolsRuntimeError> {
        let target = self.identity_tool_id().ok_or_else(|| {
            ToolsRuntimeError::Refused("there is no identity tool to ask".to_string())
        })?;
        let call = BridgedCall {
            caller: tool_id,
            function_hash: self.identity_function_hash(target).await?,
            target,
        };
        self.personal_space
            .publish(match permission {
                Permission::Granted => PersonalOp::GrantBridgedCallPermission(call),
                Permission::Denied => PersonalOp::DenyBridgedCallPermission(call),
            })
            .await?;
        Ok(())
    }

    async fn identity_function_hash(
        &self,
        identity_tool: NetworkId,
    ) -> Result<FunctionHash, ToolsRuntimeError> {
        let tool = self.get(identity_tool).await?;
        Ok(identity_function(&tool)?.definition.hash)
    }

    pub(super) fn identity_tool_id(&self) -> Option<NetworkId> {
        self.personal_space.contents().borrow().identity_tool_id
    }
}

fn identity_function(tool: &Tool) -> Result<&ToolFunction, ToolsRuntimeError> {
    tool.functions()
        .iter()
        .find(|(name, _)| name.as_str() == IDENTITY_FUNCTION_NAME)
        .map(|(_, function)| function)
        .ok_or_else(|| {
            ToolsRuntimeError::Refused("the identity tool does not say who it is".to_string())
        })
}

fn topic_id_of_identity(node: &ToolNode) -> Result<Option<TopicId>, ToolNodeError> {
    Ok(node
        .list_topics()?
        .into_iter()
        .find_map(|topic| match topic {
            Topic::Space { id, topic_type } if topic_type == IDENTITY_TOPIC_TYPE => Some(id),
            _ => None,
        }))
}

/// Made the first time the person says who they are.
async fn private_topic_of_identity(node: &ToolNode) -> Result<SpaceTopic, ToolNodeError> {
    let private_topic = match topic_id_of_identity(node)? {
        Some(id) => node.get_synced_private_topic(&id)?,
        None => node.create_space(IDENTITY_TOPIC_TYPE).await?,
    };
    private_topic.wait_until_joined().await?;
    Ok(private_topic)
}

fn saved_identity(node: &ToolNode) -> Result<Option<Op>, ToolNodeError> {
    let Some(topic) = topic_id_of_identity(node)? else {
        return Ok(None);
    };
    Ok(node.own_last_op(&topic)?)
}

#[cfg(test)]
mod tests;

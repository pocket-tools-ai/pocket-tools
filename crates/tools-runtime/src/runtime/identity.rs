//! To the other tools it is one more tool, asked with a bridged call. See
//! `docs/identity.md`.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tool::{
    DefinitionHash, Op, Tool, ToolBundle, ToolId, TopicId,
    api::{Base64, CreateGroupOptions},
    queries_and_mutations::Definition,
};
use tool_node::{ToolNode, ToolNodeError, ToolTopic};
use tool_store::Topic;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{BridgedCall, Permission, PersonalOp};

const IDENTITY_QUERY_NAME: &str = "identity";
const IDENTITY_TOPIC_TYPE: &str = "identity";
const SET_IDENTITY_OP_TYPE: &str = "set-identity";

/// The app's first screen waits for the name.
const NAME_WAIT: Duration = Duration::from_secs(5);

/// `LeftAsItWas` is also for a picture that could not be read, not to lose it.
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPermission {
    pub tool_id: ToolId,
    pub permission: Permission,
}

impl ToolsRuntime {
    /// From then on it stays as the person has it, whatever files a later version of
    /// the app carries.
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
        // Before it is installed: stopped in between, the next start makes another.
        // The other way round, this one would be left among the person's tools.
        self.personal_space
            .publish(PersonalOp::SetIdentityTool {
                network_id: new_tool.tool().network_id(),
            })
            .await?;
        self.install_with_changing_locked(new_tool).await?;
        Ok(())
    }

    pub async fn save_identity(
        &self,
        name: &str,
        avatar: AvatarChange,
    ) -> Result<(), ToolsRuntimeError> {
        // One at a time: two first ones would each start a private group.
        let _changing = self.changing.lock().await;
        let tool_id = self.identity_tool_id().ok_or_else(|| {
            ToolsRuntimeError::Refused("there is no identity tool to save it in".to_string())
        })?;
        let tool = self.compiled_tool(tool_id).await?;
        let saved: Result<(), ToolsRuntimeError> = self
            .with_node(tool, async |node| {
                let private_group = get_or_create_identity_topic(node).await?;
                let avatar = match avatar {
                    AvatarChange::LeftAsItWas => {
                        let saved = node.own_last_op(&private_group.id())?;
                        saved.and_then(|op| op.written.blobs.first().copied())
                    }
                    AvatarChange::Removed => None,
                    AvatarChange::Replaced { jpeg_base64 } => {
                        let Base64(jpeg) = serde_json::from_value(json!(jpeg_base64))
                            .map_err(|error| ToolsRuntimeError::Refused(error.to_string()))?;
                        let topic = Some(private_group.id());
                        let blob = node.store_blob(jpeg, "image/jpeg", topic).await?;
                        // What is saved must never name a picture the device could
                        // lose.
                        self.blobs.flush_to_disk().await?;
                        Some(blob)
                    }
                };
                private_group
                    .publish(
                        SET_IDENTITY_OP_TYPE,
                        json!({ "name": name }),
                        avatar.into_iter().collect(),
                    )
                    .await?;
                Ok(())
            })
            .await?;
        saved?;
        self.start_updating_my_shared_profile();
        Ok(())
    }

    /// Empty until they say it; None if there is no identity tool.
    pub async fn identity_name(&self) -> Result<Option<String>, ToolsRuntimeError> {
        let Some(tool_id) = self.identity_tool_id() else {
            return Ok(None);
        };
        // It is named before it is installed.
        let Some(record) = self.find_tool_record(tool_id) else {
            return Ok(None);
        };
        // Without opening its node: were that too slow, the first start would go
        // on without asking them.
        let dir = self.data_folder.network_dir(record.network_id)?;
        if tool_node::subscribed_topics_in(&dir).is_ok_and(|topics| topics.is_empty()) {
            return Ok(Some(String::new()));
        }
        let tool = self.compiled_tool(tool_id).await?;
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
        let tool = self.compiled_tool(tool_id).await?;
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
        let definition_hash = self.identity_definition_hash(identity_tool).await?;
        let personal = self.personal_space.contents();
        let decided = &personal.borrow().decided_permissions;
        let permission_of = |tool_id| {
            let permissions = &decided.get(&(tool_id, definition_hash))?.permissions;
            permissions.get(&identity_tool).copied()
        };
        let tool_ids = self
            .tool_records()
            .into_iter()
            .map(|record| record.tool_id());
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
            definition_hash: self.identity_definition_hash(target).await?,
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

    async fn identity_definition_hash(
        &self,
        identity_tool: ToolId,
    ) -> Result<DefinitionHash, ToolsRuntimeError> {
        let tool = self.compiled_tool(identity_tool).await?;
        Ok(identity_definition(&tool)?.hash)
    }

    pub(super) fn identity_tool_id(&self) -> Option<ToolId> {
        self.personal_space.contents().borrow().identity_tool_id
    }
}

fn identity_definition(tool: &Tool) -> Result<&Definition, ToolsRuntimeError> {
    let identity = tool.queries().get(IDENTITY_QUERY_NAME);
    identity.map(|query| query.definition()).ok_or_else(|| {
        ToolsRuntimeError::Refused("the identity tool does not say who it is".to_string())
    })
}

fn topic_id_of_identity(node: &ToolNode) -> Result<Option<TopicId>, ToolNodeError> {
    Ok(node
        .list_topics()?
        .into_iter()
        .find_map(|topic| match topic {
            Topic::Group { id, topic_type } if topic_type == IDENTITY_TOPIC_TYPE => Some(id),
            _ => None,
        }))
}

/// Made the first time the person says who they are.
async fn get_or_create_identity_topic(node: &ToolNode) -> Result<ToolTopic, ToolNodeError> {
    let private_group = match topic_id_of_identity(node)? {
        Some(id) => node.get_open_topic(&id)?,
        None => {
            node.create_group(IDENTITY_TOPIC_TYPE, CreateGroupOptions { private: true })
                .await?
        }
    };
    private_group.wait_until_joined().await?;
    Ok(private_group)
}

fn saved_identity(node: &ToolNode) -> Result<Option<Op>, ToolNodeError> {
    let Some(topic) = topic_id_of_identity(node)? else {
        return Ok(None);
    };
    Ok(node.own_last_op(&topic)?)
}

#[cfg(test)]
mod tests;

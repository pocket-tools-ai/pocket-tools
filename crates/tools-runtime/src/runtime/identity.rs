//! The identity tool: who the person is, in a tool of their own that the app
//! makes for them. It is one more tool to the others, which ask it with a
//! bridged call; only here is it known to be special. See
//! `docs/identity.md`.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tool::{
    FunctionHash, NetworkId, Tool, ToolBundle,
    api::{Base64, CallToOtherTools},
    functions::{OtherToolsError, ToolFunction},
};
use tool_node::{OtherTools, ToolNode, ToolNodeError};
use tool_store::Topic;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::{BridgedCall, Permission, PersonalOp};

const IDENTITY_FUNCTION_NAME: &str = "identity";
const IDENTITY_TOPIC_TYPE: &str = "identity";
const SET_IDENTITY_OP_TYPE: &str = "set-identity";
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    /// Empty until the person says it.
    pub name: String,
    pub avatar_jpeg_base64: Option<String>,
}

/// A tool that asked who the person is, and what they said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPermission {
    pub tool_id: NetworkId,
    pub permission: Permission,
}

#[derive(Deserialize)]
struct IdentityFunctionOutput {
    name: String,
    avatar: Option<String>,
}

struct RefusesCallsToOtherTools;

impl OtherTools for RefusesCallsToOtherTools {
    fn call(&self, _call: CallToOtherTools) -> BoxFuture<'_, Result<Value, OtherToolsError>> {
        Box::pin(async {
            Err(OtherToolsError::Failed(
                "the identity tool calls no other".to_string(),
            ))
        })
    }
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
            && self.installed(tool_id).is_some()
        {
            return Ok(());
        }
        let new_tool = self.check_new_tool(self.made_here(files)?).await?;
        let _changing = self.changing.lock().await;
        // Said before it is installed: stopped in between, the next start
        // makes another, where the other way round this one would be left
        // among the person's tools.
        self.personal_space
            .publish(PersonalOp::SetIdentityTool {
                network_id: new_tool.network_id(),
            })
            .await?;
        self.begin(Arc::new(new_tool)).await?;
        Ok(())
    }

    /// The whole of who the person is, in place of what they had said.
    pub async fn save_identity(&self, identity: Identity) -> Result<(), ToolsRuntimeError> {
        // One at a time: two first ones would each start a private topic.
        let _changing = self.changing.lock().await;
        let tool_id = self.identity_tool_id().ok_or_else(|| {
            ToolsRuntimeError::Refused("there is no identity tool to save it in".to_string())
        })?;
        let avatar_jpeg = identity
            .avatar_jpeg_base64
            .map(|avatar| serde_json::from_value::<Base64>(json!(avatar)))
            .transpose()
            .map_err(|error| ToolsRuntimeError::Refused(error.to_string()))?;
        let tool = self.get(tool_id).await?;
        self.with_node(tool, async |node| {
            publish_identity(node, &identity.name, avatar_jpeg).await
        })
        .await??;
        Ok(())
    }

    /// Who the person is, or nothing where there never was an identity tool.
    pub async fn identity(&self) -> Result<Option<Identity>, ToolsRuntimeError> {
        let Some(tool_id) = self.identity_tool_id() else {
            return Ok(None);
        };
        let tool = self.get(tool_id).await?;
        let function = identity_function(&tool)?;
        let deadline = Instant::now() + ANSWER_LIMIT;
        let output = self
            .with_node_by(deadline, tool.clone(), async |node| {
                node.execute_call(function, &json!({}), &RefusesCallsToOtherTools, deadline)
                    .await
            })
            .await?
            .ok_or_else(|| {
                ToolsRuntimeError::Refused("the identity tool took too long to open".to_string())
            })??;
        let IdentityFunctionOutput { name, avatar } = serde_json::from_value(output)
            .map_err(|error| ToolsRuntimeError::Refused(error.to_string()))?;
        Ok(Some(Identity {
            name,
            avatar_jpeg_base64: avatar,
        }))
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
        let tool_ids = self.recorded().into_iter().map(|record| record.network_id);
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

async fn publish_identity(
    node: &ToolNode,
    name: &str,
    avatar_jpeg: Option<Base64>,
) -> Result<(), ToolNodeError> {
    let started = node
        .list_topics()?
        .into_iter()
        .find_map(|topic| match topic {
            Topic::Space { id, topic_type } if topic_type == IDENTITY_TOPIC_TYPE => Some(id),
            _ => None,
        });
    let private_topic = match started {
        Some(id) => node.open_space(&id)?,
        None => node.create_space(IDENTITY_TOPIC_TYPE).await?,
    };
    private_topic.wait_until_joined().await?;
    let mut blobs = Vec::new();
    if let Some(Base64(jpeg)) = avatar_jpeg {
        let topic = Some(private_topic.id());
        blobs.push(node.store_blob(jpeg, "image/jpeg", topic).await?);
    }
    private_topic
        .publish(SET_IDENTITY_OP_TYPE, json!({ "name": name }), blobs)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;

//! The identity tool: who the person is, in a tool of its own that comes
//! with the app. It is one more tool to the others, which ask it with a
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
    NetworkId, ToolBundle, api::CallToOtherTools, functions::OtherToolsError, is_kept_by_the_app,
};
use tool_node::OtherTools;

use super::{ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::PersonalOp;

const IDENTITY_FUNCTION_NAME: &str = "identity";
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub tool_id: NetworkId,
    /// Empty until the person says it.
    pub name: String,
    pub avatar_jpeg_base64: Option<String>,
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
    /// Installs the identity tool from the files the app carries, or moves
    /// the one installed to them if they are not the ones it runs.
    pub async fn install_or_update_identity_tool(
        &self,
        shipped: ToolBundle,
    ) -> Result<(), ToolsRuntimeError> {
        if let Some(tool_id) = self.identity_tool_id()
            && self.installed(tool_id).is_some()
        {
            let running = self.bundle(tool_id).await?;
            if !have_same_files_except_those_the_app_writes(&running, &shipped) {
                self.publish_new_version(tool_id, shipped).await?;
            }
            return Ok(());
        }
        let new_tool = self.check_new_tool(self.made_here(shipped)?).await?;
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

    /// Who the person is, or nothing where there never was an identity tool.
    pub async fn identity(&self) -> Result<Option<Identity>, ToolsRuntimeError> {
        let Some(tool_id) = self.identity_tool_id() else {
            return Ok(None);
        };
        let tool = self.get(tool_id).await?;
        let function = tool
            .functions()
            .iter()
            .find(|(name, _)| name.as_str() == IDENTITY_FUNCTION_NAME)
            .map(|(_, function)| function)
            .ok_or_else(|| {
                ToolsRuntimeError::Refused("the identity tool does not say who it is".to_string())
            })?;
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
            tool_id,
            name,
            avatar_jpeg_base64: avatar,
        }))
    }

    pub(super) fn identity_tool_id(&self) -> Option<NetworkId> {
        self.personal_space.contents().borrow().identity_tool_id
    }
}

fn have_same_files_except_those_the_app_writes(one: &ToolBundle, other: &ToolBundle) -> bool {
    let files_of_the_tool = |bundle: &ToolBundle| {
        let files = bundle.files().clone().into_iter();
        files
            .filter(|(path, _)| !is_kept_by_the_app(path))
            .collect::<Vec<_>>()
    };
    files_of_the_tool(one) == files_of_the_tool(other)
}

#[cfg(test)]
mod tests;

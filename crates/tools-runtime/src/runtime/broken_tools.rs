//! A tool that worked when it was installed may not compile in a later version of the app. It
//! can't run, but it can be edited, and updated, unless what broke is what no edit changes.

use std::sync::Arc;

use serde::Serialize;
use tool::{Problem, Tool, ToolId, ToolToRepair};

#[cfg(feature = "testing")]
use super::locked;
use super::{ToolsRuntime, ToolsRuntimeError, run_blocking};
#[cfg(feature = "testing")]
use crate::personal_space::{PersonalOp, ToolRecord};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BrokenTool {
    pub tool_id: ToolId,
    /// False when what is wrong is in its rules, which its data depends on.
    pub can_be_repaired: bool,
}

pub struct ToolToEdit {
    /// Only what still works of it, never to be run, if there are `problems`.
    pub tool: Arc<Tool>,
    /// What keeps it from compiling.
    pub problems: Vec<Problem>,
}

impl ToolsRuntime {
    pub async fn broken_tools(&self) -> Vec<BrokenTool> {
        let mut broken = Vec::new();
        for record in self.tool_records() {
            broken.extend(self.broken_tool(record.tool_id()).await);
        }
        broken
    }

    /// None if it works.
    pub async fn broken_tool(&self, tool_id: ToolId) -> Option<BrokenTool> {
        let Err(ToolsRuntimeError::Tool(problems)) = self.compiled_tool(tool_id).await else {
            return None;
        };
        log::warn!("{tool_id} no longer works: {problems}");
        Some(BrokenTool {
            tool_id,
            can_be_repaired: self.tool_to_edit(tool_id).await.is_ok(),
        })
    }

    pub async fn tool_to_edit(&self, tool_id: ToolId) -> Result<ToolToEdit, ToolsRuntimeError> {
        match self.compiled_tool(tool_id).await {
            Ok(tool) => Ok(ToolToEdit {
                tool,
                problems: Vec::new(),
            }),
            Err(ToolsRuntimeError::Tool(_)) => {
                let files = self
                    .read_bundle(self.tool_record(tool_id)?.bundle_hash)
                    .await?;
                let ToolToRepair { tool, problems } =
                    run_blocking(move || Ok(files.compile_for_repair()?)).await?;
                Ok(ToolToEdit {
                    tool: Arc::new(tool),
                    problems,
                })
            }
            Err(error) => Err(error),
        }
    }
}

#[cfg(feature = "testing")]
impl ToolsRuntime {
    pub(crate) async fn run_unchecked(&self, tool_id: ToolId, version: &tool::ToolBundle) {
        let _changing = self.changing.lock().await;
        let network_id = self.tool_record(tool_id).unwrap().network_id;
        let (bundle_hash, _kept) = self.blobs.put_bundle(version).await.unwrap();
        self.blobs
            .keep_running_bundles(network_id, &[bundle_hash])
            .await
            .unwrap();
        let installed = PersonalOp::ToolInstalled(ToolRecord {
            network_id,
            bundle_hash,
            cloned_from: None,
        });
        self.personal_space.publish(installed).await.unwrap();
        locked(&self.compiled).remove(&tool_id);
    }
}

#[cfg(test)]
mod tests;

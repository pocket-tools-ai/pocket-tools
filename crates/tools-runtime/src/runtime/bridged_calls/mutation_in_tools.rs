use std::sync::{Arc, Mutex};

use serde_json::Value;
use tool::{ToolId, api::InputFile};
use tool_node::{Checkpoint, CreationOrder, UnpublishedWrites, WritesOfNode, publish_in_order};

use super::BridgedCallError;
use crate::runtime::{locked, networks::HeldNode};

/// What one mutation of a page writes in every tool it leads to. Each tool is
/// there once, however many times it is called: it reads what it wrote before.
pub(in crate::runtime) struct MutationInTools {
    /// Those of the input the page gave.
    files: Vec<InputFile>,
    order: CreationOrder,
    tools: Mutex<Vec<Arc<WrittenTool>>>,
}

pub(super) struct WrittenTool {
    tool_id: ToolId,
    pub(super) held: Arc<HeldNode>,
    pub(super) writes: UnpublishedWrites,
}

/// Of each tool there was then.
pub(super) struct CheckpointInTools(Vec<Checkpoint>);

impl MutationInTools {
    pub(in crate::runtime) fn with_files(files: Vec<InputFile>) -> Self {
        MutationInTools {
            files,
            order: CreationOrder::default(),
            tools: Mutex::default(),
        }
    }

    pub(super) fn files(&self) -> &[InputFile] {
        &self.files
    }

    pub(super) fn tool(&self, tool_id: ToolId) -> Option<Arc<WrittenTool>> {
        let tools = locked(&self.tools);
        tools.iter().find(|tool| tool.tool_id == tool_id).cloned()
    }

    pub(super) fn add_tool(
        &self,
        tool_id: ToolId,
        held: Arc<HeldNode>,
    ) -> Result<Arc<WrittenTool>, BridgedCallError> {
        let writes = tokio::task::block_in_place(|| {
            UnpublishedWrites::on_a_copy_of(&held.node, self.order.clone())
        });
        let added = Arc::new(WrittenTool {
            tool_id,
            held,
            writes: writes.map_err(|error| error.to_string())?,
        });
        locked(&self.tools).push(added.clone());
        Ok(added)
    }

    pub(super) fn checkpoint(&self) -> Result<CheckpointInTools, BridgedCallError> {
        let tools = locked(&self.tools);
        let checkpoints = tools.iter().map(|tool| tool.writes.checkpoint());
        let checkpoints = checkpoints.collect::<Result<_, _>>();
        Ok(CheckpointInTools(
            checkpoints.map_err(|error| error.to_string())?,
        ))
    }

    pub(super) fn go_back_to(
        &self,
        CheckpointInTools(checkpoints): CheckpointInTools,
    ) -> Result<(), BridgedCallError> {
        let mut tools = locked(&self.tools);
        // Those added since wrote nothing then.
        tools.truncate(checkpoints.len());
        for (tool, checkpoint) in tools.iter().zip(checkpoints) {
            let gone_back = tool.writes.go_back_to(checkpoint);
            gone_back.map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    pub(super) async fn publish(&self, output: Value) -> Result<Value, BridgedCallError> {
        let tools = locked(&self.tools).clone();
        let writes: Vec<WritesOfNode> = tools
            .iter()
            .map(|tool| WritesOfNode {
                node: &tool.held.node,
                writes: &tool.writes,
            })
            .collect();
        let published = publish_in_order(&writes, output).await;
        published.map_err(|error| error.to_string().into())
    }
}

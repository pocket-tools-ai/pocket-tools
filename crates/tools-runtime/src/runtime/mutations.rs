use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tool::{ToolId, api::OwnCodeCall};

use super::{ToolsRuntime, ToolsRuntimeError};

/// For its code alone: not for its turn, nor for publishing what it wrote.
const OWN_CODE_LIMIT: Duration = Duration::from_secs(30);

impl ToolsRuntime {
    /// Only of a tool the person has open. Queries run all at once, and
    /// mutations one at a time, whichever tool they are of.
    pub async fn run_own_code(
        &self,
        tool_id: ToolId,
        call: OwnCodeCall,
    ) -> Result<Value, ToolsRuntimeError> {
        match call {
            OwnCodeCall::Query { name, input } => {
                let node = self.node_of_open_tool(tool_id).await?;
                let texts = node.tool().texts_for(&self.preferred_languages());
                let deadline = Instant::now() + OWN_CODE_LIMIT;
                let answer = node.run_query(&name, &input, &texts, deadline).await?;
                Ok(json!(answer))
            }
            OwnCodeCall::Mutate { name, input, files } => {
                let _mutating = self.mutating.lock().await;
                // Only now: it may have moved to another version meanwhile.
                self.node_of_open_tool(tool_id).await?;
                let tool = self.compiled_tool(tool_id).await?;
                let texts = tool.texts_for(&self.preferred_languages());
                // As work on the node, which then stays open until all of it is
                // published, also if the person closes the tool.
                let running = self.with_node(tool, async |node| {
                    let deadline = Instant::now() + OWN_CODE_LIMIT;
                    node.run_mutation(&name, &input, &files, &texts, deadline)
                        .await
                });
                Ok(running.await??)
            }
        }
    }
}

#[cfg(test)]
mod tests;

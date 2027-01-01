//! What a tool's page asks of its queries and mutations. See
//! `docs/queries-and-mutations.md`.

use std::{
    collections::BTreeSet,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tool::{ToolId, api::OwnCodeCall};

use super::{
    ToolsRuntime,
    bridged_calls::{BridgedCallError, Chain, MutationInTools, PersonsDecisions},
    followed_queries::FollowedQueryId,
    locked,
};

/// For all the code of a chain of calls: not for its turn, nor for publishing
/// what it wrote.
const CODE_LIMIT: Duration = Duration::from_secs(30);

impl ToolsRuntime {
    /// Only of a tool the person has open. Queries run all at once, and
    /// mutations one at a time, whichever tool they are of.
    pub async fn run_own_code(
        &self,
        tool_id: ToolId,
        call: OwnCodeCall,
        decisions: &PersonsDecisions,
    ) -> Result<Value, BridgedCallError> {
        match call {
            OwnCodeCall::Query {
                name,
                input,
                followed_as,
            } => {
                let following = followed_as.map(|followed_as| FollowedQueryId {
                    tool_id,
                    followed_as,
                });
                // Followed first: closing the tool unfollows all it finds.
                let (followed, _last_run) = following
                    .as_ref()
                    .map(|id| self.follow_query(id.clone()))
                    .unzip();
                if let Err(not_open) = self.node_of_open_tool(tool_id).await {
                    if let Some(id) = &following {
                        self.unfollow_query(id);
                    }
                    return Err(not_open.into());
                }
                let tool = self.compiled_tool(tool_id).await?;
                let query = tool.queries().get(name.as_str());
                let query = query.ok_or_else(|| format!("this tool has no queries/{name}/"))?;
                let own_reads = Mutex::new(BTreeSet::new());
                let chain = Chain {
                    tools: self,
                    decisions,
                    deadline: Instant::now() + CODE_LIMIT,
                    mutation: None,
                    following: followed,
                    page_of: tool_id,
                    own_reads: &own_reads,
                    held_nodes: Mutex::default(),
                    decision_needed: Mutex::default(),
                };
                let output = chain.query(&tool, query, &input, 0).await?;
                Ok(json!({ "output": output, "reads": *locked(&own_reads) }))
            }
            OwnCodeCall::UnfollowQuery { followed_as } => {
                self.unfollow_query(&FollowedQueryId {
                    tool_id,
                    followed_as,
                });
                Ok(Value::Null)
            }
            OwnCodeCall::Mutate { name, input, files } => {
                let _mutating = self.mutating.lock().await;
                // Only now: it may have moved to another version meanwhile.
                self.node_of_open_tool(tool_id).await?;
                let tool = self.compiled_tool(tool_id).await?;
                let mutation = tool.mutations().get(name.as_str());
                let mutation =
                    mutation.ok_or_else(|| format!("this tool has no mutations/{name}/"))?;
                let own_reads = Mutex::default();
                let chain = Chain {
                    tools: self,
                    decisions,
                    deadline: Instant::now() + CODE_LIMIT,
                    mutation: Some(MutationInTools::with_files(files)),
                    following: None,
                    page_of: tool_id,
                    own_reads: &own_reads,
                    held_nodes: Mutex::default(),
                    decision_needed: Mutex::default(),
                };
                let output = chain.mutate(&tool, mutation, &input, 0).await?;
                // The nodes stay open until all of it is published, also if the
                // person closes the tool.
                chain.publish(output).await
            }
        }
    }
}

#[cfg(test)]
mod tests;

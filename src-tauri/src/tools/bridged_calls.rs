//! A bridged call: one of the person's tools calls another, through the
//! app. Which may is the person's to say: see `permissions` and `docs/bridged-calls.md`.

mod permissions;

pub use permissions::{BridgedCallPermissions, CallTargets, PermissionsDecision};

use std::{sync::Arc, time::Duration};

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tool::{
    NetworkId, Tool,
    api::{CallToOtherTools, CalledTool, CalledToolResult},
    functions::FunctionDefinition,
};
use tool_node::OtherTools;

use super::Tools;

const MAX_DEPTH: usize = 5;
/// How long a tool that only reads has to answer, with the time its network
/// takes to open. Two that wait for each other's would wait for ever.
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

/// Why a call waits for the person, in the middle of it.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PausedFor {
    /// Which tools may answer: kept with `set_bridged_call_permissions`
    /// before the call resumes.
    DecidePermissions {
        permissions: BridgedCallPermissions,
        call_targets: CallTargets,
        /// Those it would go to as things are.
        targets_to_call: Vec<NetworkId>,
    },
    /// Whether `target` may do this now.
    ConfirmChange { title: String, target: NetworkId },
}

/// What a paused call goes on with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ResumedWith {
    PermissionsDecided,
    ChangeConfirmed,
    ChangeRefused,
    /// They closed it, or left.
    NothingDecided,
}

/// Where the person sees the tool that calls, and decides.
pub trait CallerScreen: Send + Sync {
    fn pause_call(&self, paused_for: PausedFor) -> BoxFuture<'_, ResumedWith>;
}

/// A tool as it calls the others: from its page, or from the code of a
/// function as it answers another call.
#[derive(Clone)]
pub struct CallingTool {
    tools: Tools,
    tool: Arc<Tool>,
    screen: Arc<dyn CallerScreen>,
    /// The tools called to get here, this one the last: none for a page.
    call_chain: Vec<NetworkId>,
}

impl CallingTool {
    pub fn from_page(tools: &Tools, tool: Arc<Tool>, screen: Arc<dyn CallerScreen>) -> Self {
        CallingTool {
            tools: tools.clone(),
            tool,
            screen,
            call_chain: Vec::new(),
        }
    }

    pub async fn call(&self, call: CallToOtherTools) -> Result<Value, String> {
        let definition = self.tool.external_function_called(&call)?;
        if !definition.is_read_only() && !self.call_chain.is_empty() {
            return Err("only a tool's page can call what writes".into());
        }
        if self.call_chain.len() == MAX_DEPTH {
            return Err("too many tools call each other for this".into());
        }
        let call_targets = match &call {
            CallToOtherTools::CallOne { .. } => CallTargets::One,
            CallToOtherTools::CallAll { .. } => CallTargets::All,
        };
        let targets = self.targets_to_call(definition, call_targets).await;
        if targets.is_empty() {
            return call.result_when_no_tool_answers();
        }
        match &call {
            CallToOtherTools::CallOne { input, .. } => {
                self.call_one(targets[0], definition, input).await
            }
            CallToOtherTools::CallAll { input, .. } => {
                self.call_all(&targets, definition, input).await
            }
        }
    }

    async fn call_one(
        &self,
        target: NetworkId,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, String> {
        if definition.is_destructive() {
            self.confirm(definition, target).await?;
        }
        self.execute_on_target(target, definition, input).await
    }

    async fn call_all(
        &self,
        targets: &[NetworkId],
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, String> {
        let mut results = Vec::new();
        for target in targets {
            let tool = self.called_tool(*target).await?;
            let result = self.execute_on_target(*target, definition, input).await;
            results.push(CalledToolResult { tool, result });
        }
        Ok(json!(results))
    }

    /// By the permissions as the person leaves them, asked first if there is
    /// something to decide: none if they decide nothing.
    async fn targets_to_call(
        &self,
        definition: &FunctionDefinition,
        call_targets: CallTargets,
    ) -> Vec<NetworkId> {
        let permissions = self.permissions(definition).await;
        if !permissions.has_something_to_decide(call_targets) {
            return permissions.targets_to_call(call_targets);
        }
        // What they say to the one before may settle this one.
        let _asking = self.tools.one_question_at_a_time.lock().await;
        let permissions = self.permissions(definition).await;
        if !permissions.has_something_to_decide(call_targets) {
            return permissions.targets_to_call(call_targets);
        }
        let paused_for = PausedFor::DecidePermissions {
            targets_to_call: permissions.targets_to_call(call_targets),
            permissions,
            call_targets,
        };
        if self.screen.pause_call(paused_for).await != ResumedWith::PermissionsDecided {
            return Vec::new();
        }
        let permissions = self.permissions(definition).await;
        permissions.targets_to_call(call_targets)
    }

    async fn permissions(&self, definition: &FunctionDefinition) -> BridgedCallPermissions {
        self.tools.permissions_of_call(&self.tool, definition).await
    }

    async fn confirm(
        &self,
        definition: &FunctionDefinition,
        target: NetworkId,
    ) -> Result<(), String> {
        let paused_for = PausedFor::ConfirmChange {
            title: definition.title.clone(),
            target,
        };
        let _asking = self.tools.one_question_at_a_time.lock().await;
        if self.screen.pause_call(paused_for).await != ResumedWith::ChangeConfirmed {
            return Err("the person did not allow it".into());
        }
        Ok(())
    }

    async fn called_tool(&self, target: NetworkId) -> Result<CalledTool, String> {
        let tool = self.tools.get(target).await.map_err(as_text)?;
        Ok(CalledTool {
            id: target,
            name: tool.name().to_string(),
        })
    }

    async fn execute_on_target(
        &self,
        target: NetworkId,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, String> {
        // One waiting for itself would never answer.
        if self.call_chain.contains(&target) {
            return Err("it is already answering what led to this".into());
        }
        let tool = self.tools.get(target).await.map_err(as_text)?;
        let Some(function) = tool.function(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        let target_as_it_calls = CallingTool {
            tool: tool.clone(),
            call_chain: [self.call_chain.as_slice(), &[target]].concat(),
            ..self.clone()
        };
        let executing = self.tools.with_node(tool.clone(), async |node| {
            node.execute_call(function, input, &target_as_it_calls)
                .await
        });
        // One that writes is never left halfway.
        let executed = if definition.is_read_only() {
            let executed = tokio::time::timeout(ANSWER_LIMIT, executing).await;
            executed.map_err(|_| "it took too long to answer")?
        } else {
            executing.await
        };
        executed.map_err(as_text)?.map_err(as_text)
    }
}

fn as_text(error: impl std::error::Error) -> String {
    error.to_string()
}

impl OtherTools for CallingTool {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, String>> {
        Box::pin(self.call(call))
    }
}

#[cfg(test)]
mod tests;

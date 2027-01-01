//! A call that needs the person to decide something fails having done nothing,
//! and is made again once they have. See `docs/bridged-calls.md`.

mod permissions;

pub use permissions::{BridgedCallPermissions, CallTargets};

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tool::{
    FunctionHash, Tool, ToolId,
    api::{CallToOtherTools, CalledTool, CalledToolResult},
    functions::{CallError, FunctionDefinition, OtherToolsError},
};
use tool_node::{OtherTools, ToolNodeError};

use super::ToolsRuntime;

const MAX_DEPTH: usize = 5;
/// Of the whole chain: two tools that wait for each other would never end.
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DecisionNeeded {
    /// Answered with `set_bridged_call_permissions`, `AllowedForNow` or
    /// `UndecidedCall`.
    Permissions {
        permissions: BridgedCallPermissions,
        call_targets: CallTargets,
        /// If the person decides nothing.
        targets_to_call: Vec<ToolId>,
    },
    /// If they agree, the call is made again with it as `confirmed_target`.
    Confirmation {
        title: String,
        target: ToolId,
        target_name: String,
    },
}

/// The person was asked and left it for later: it goes to those granted already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UndecidedCall {
    pub caller: ToolId,
    pub function_hash: FunctionHash,
    pub call_targets: CallTargets,
}

/// Until the tool that calls is closed. Nothing is kept.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AllowedForNow {
    pub caller: ToolId,
    pub function_hash: FunctionHash,
    pub call_targets: CallTargets,
    pub targets: Vec<ToolId>,
}

#[derive(thiserror::Error, Clone, Debug, PartialEq)]
pub enum BridgedCallError {
    #[error("{0}")]
    Failed(String),
    #[error("the person has to decide first")]
    DecisionNeeded(Box<DecisionNeeded>),
}

impl From<&str> for BridgedCallError {
    fn from(why: &str) -> Self {
        BridgedCallError::Failed(why.to_string())
    }
}

impl From<String> for BridgedCallError {
    fn from(why: String) -> Self {
        BridgedCallError::Failed(why)
    }
}

#[derive(Clone)]
pub struct CallingTool {
    tools: ToolsRuntime,
    tool: Arc<Tool>,
    left_undecided: Arc<[UndecidedCall]>,
    allowed_for_now: Arc<[AllowedForNow]>,
    /// For this call only.
    confirmed_target: Option<ToolId>,
    /// This one last; empty for a page.
    call_chain: Vec<ToolId>,
    /// Of the whole chain.
    deadline: Option<Instant>,
}

impl CallingTool {
    pub fn from_page(
        tools: &ToolsRuntime,
        tool: Arc<Tool>,
        left_undecided: Vec<UndecidedCall>,
        allowed_for_now: Vec<AllowedForNow>,
        confirmed_target: Option<ToolId>,
    ) -> Self {
        CallingTool {
            tools: tools.clone(),
            tool,
            left_undecided: left_undecided.into(),
            allowed_for_now: allowed_for_now.into(),
            confirmed_target,
            call_chain: Vec::new(),
            deadline: None,
        }
    }

    pub async fn call(&self, call: CallToOtherTools) -> Result<Value, BridgedCallError> {
        let definition = self.tool.external_function_called(&call)?;
        if !definition.is_read_only() && !self.call_chain.is_empty() {
            return Err("only a tool's page can call what writes".into());
        }
        if self.call_chain.len() == MAX_DEPTH {
            return Err("too many tools call each other for this".into());
        }
        let call_targets = match &call {
            CallToOtherTools::CallOne { options, .. } => {
                options.tool.map_or(CallTargets::One, CallTargets::Only)
            }
            CallToOtherTools::CallAll { .. } => CallTargets::All,
        };
        let targets = self.targets_to_call(definition, call_targets).await?;
        if targets.is_empty() {
            return Ok(call.result_when_no_tool_answers()?);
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
        target: ToolId,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        if definition.is_destructive() && self.confirmed_target != Some(target) {
            let preferred = self.tools.preferred_languages();
            let title = self.tool.function_title_for(&preferred, definition);
            let target_tool = self.compiled_target(target).await?;
            return Err(BridgedCallError::DecisionNeeded(Box::new(
                DecisionNeeded::Confirmation {
                    title: title.to_string(),
                    target,
                    target_name: target_tool.name_for(&preferred).to_string(),
                },
            )));
        }
        let tool = self.compiled_target(target).await?;
        self.execute_on_target(tool, definition, input).await
    }

    async fn call_all(
        &self,
        targets: &[ToolId],
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        let preferred = self.tools.preferred_languages();
        let mut results = Vec::new();
        for &id in targets {
            // Deleted since.
            let Ok(target) = self.tools.compiled_tool(id).await else {
                continue;
            };
            let name = target.name_for(&preferred).to_string();
            let result = match self.execute_on_target(target, definition, input).await {
                Ok(output) => Ok(output),
                Err(BridgedCallError::Failed(why)) => Err(why),
                Err(needed) => return Err(needed),
            };
            let tool = CalledTool { id, name };
            results.push(CalledToolResult { tool, result });
        }
        Ok(json!(results))
    }

    async fn targets_to_call(
        &self,
        definition: &FunctionDefinition,
        call_targets: CallTargets,
    ) -> Result<Vec<ToolId>, BridgedCallError> {
        let permissions = self.tools.permissions_of_call(&self.tool, definition).await;
        let targets_to_call = permissions.targets_to_call(call_targets);
        let this_call = UndecidedCall {
            caller: permissions.caller,
            function_hash: permissions.function_hash,
            call_targets,
        };
        let allowed_now = self.allowed_for_now.iter().find(|allowed| {
            allowed.caller == this_call.caller
                && allowed.function_hash == this_call.function_hash
                && allowed.call_targets == call_targets
        });
        if let Some(allowed) = allowed_now {
            return Ok(allowed.targets.clone());
        }
        if self.left_undecided.contains(&this_call)
            || !permissions.has_something_to_decide(call_targets)
        {
            return Ok(targets_to_call);
        }
        Err(BridgedCallError::DecisionNeeded(Box::new(
            DecisionNeeded::Permissions {
                permissions,
                call_targets,
                targets_to_call,
            },
        )))
    }

    async fn compiled_target(&self, target: ToolId) -> Result<Arc<Tool>, BridgedCallError> {
        let tool = self.tools.compiled_tool(target).await;
        tool.map_err(|error| error.to_string().into())
    }

    async fn execute_on_target(
        &self,
        target: Arc<Tool>,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        // One waiting for itself would never answer.
        if self.call_chain.contains(&target.id()) {
            return Err("it is already answering what led to this".into());
        }
        let Some(function) = target.function(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        let _mutating = if definition.is_read_only() {
            None
        } else {
            Some(self.tools.mutating.lock().await)
        };
        let deadline = self
            .deadline
            .unwrap_or_else(|| Instant::now() + ANSWER_LIMIT);
        let target_as_it_calls = CallingFunction {
            tool: CallingTool {
                tool: target.clone(),
                call_chain: [self.call_chain.as_slice(), &[target.id()]].concat(),
                deadline: Some(deadline),
                ..self.clone()
            },
            decision_needed: Mutex::default(),
        };
        let texts = target.texts_for(&self.tools.preferred_languages());
        let executing = self
            .tools
            .with_node_by(deadline, target.clone(), async |node| {
                node.execute_call(function, input, &target_as_it_calls, &texts, deadline)
                    .await
            });
        let executed = executing.await.map_err(|error| error.to_string())?;
        match executed.ok_or("it took too long to answer")? {
            Ok(output) => Ok(output),
            Err(ToolNodeError::Call(CallError::Stopped)) => {
                let needed = target_as_it_calls.decision_needed.into_inner();
                let needed = needed.expect("nothing panics while holding it");
                Err(BridgedCallError::DecisionNeeded(
                    needed.expect("only this stops the code"),
                ))
            }
            Err(error) => Err(error.to_string().into()),
        }
    }
}

/// Stopped for a decision, it runs again from the start once they have decided.
struct CallingFunction {
    tool: CallingTool,
    decision_needed: Mutex<Option<Box<DecisionNeeded>>>,
}

impl OtherTools for CallingFunction {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, OtherToolsError>> {
        Box::pin(async move {
            self.tool.call(call).await.map_err(|error| match error {
                BridgedCallError::Failed(why) => OtherToolsError::Failed(why),
                BridgedCallError::DecisionNeeded(needed) => {
                    let mut decision_needed = self
                        .decision_needed
                        .lock()
                        .expect("nothing panics while holding it");
                    *decision_needed = Some(needed);
                    OtherToolsError::Stop
                }
            })
        })
    }
}

#[cfg(test)]
mod tests;

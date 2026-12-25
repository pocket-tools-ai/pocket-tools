//! A bridged call: one of the person's tools calls another. Which may is the person's to say (see `permissions`): a call that
//! needs them to decide something fails saying what, having done nothing,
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
    FunctionHash, NetworkId, Tool,
    api::{CallToOtherTools, CalledTool, CalledToolResult},
    functions::{CallError, FunctionDefinition, OtherToolsError},
};
use tool_node::{OtherTools, ToolNodeError};

use super::ToolsRuntime;

const MAX_DEPTH: usize = 5;
/// How long a tool has to answer, with the time its network takes to open
/// and what it calls on others. Two that wait for each other's would wait
/// for ever.
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

/// What only the person can decide, before the call can be made.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DecisionNeeded {
    /// Which tools may answer: kept with `set_bridged_call_permissions`
    /// and, for one alone, `set_preferred_bridged_call_target`, or
    /// an `UndecidedCall` from then on.
    Permissions {
        permissions: BridgedCallPermissions,
        call_targets: CallTargets,
        /// Those it would go to as things are.
        targets_to_call: Vec<NetworkId>,
    },
    /// Whether `target` may do this now: if so, it is the `confirmed_target`.
    Confirmation {
        title: String,
        target: NetworkId,
        target_name: String,
    },
}

/// A call whose permissions the person was asked for, and left for later: it
/// goes to those it can as things are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UndecidedCall {
    pub caller: NetworkId,
    pub function_hash: FunctionHash,
    pub call_targets: CallTargets,
}

/// A call the person let go to `targets` only this time: until the tool that
/// calls is closed, nothing kept.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AllowedForNow {
    pub caller: NetworkId,
    pub function_hash: FunctionHash,
    pub call_targets: CallTargets,
    pub targets: Vec<NetworkId>,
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

/// A tool as it calls the others: from its page, or from the code of a
/// function as it answers another call.
#[derive(Clone)]
pub struct CallingTool {
    tools: ToolsRuntime,
    tool: Arc<Tool>,
    left_undecided: Arc<[UndecidedCall]>,
    allowed_for_now: Arc<[AllowedForNow]>,
    /// The one the person let make a change, with this call only.
    confirmed_target: Option<NetworkId>,
    /// The tools called to get here, this one the last: none for a page.
    call_chain: Vec<NetworkId>,
    /// When the first of them has to have answered.
    deadline: Option<Instant>,
}

impl CallingTool {
    pub fn from_page(
        tools: &ToolsRuntime,
        tool: Arc<Tool>,
        left_undecided: Vec<UndecidedCall>,
        allowed_for_now: Vec<AllowedForNow>,
        confirmed_target: Option<NetworkId>,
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
            CallToOtherTools::CallOne { .. } => CallTargets::One,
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
        target: NetworkId,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        if definition.is_destructive() && self.confirmed_target != Some(target) {
            return Err(BridgedCallError::DecisionNeeded(Box::new(
                DecisionNeeded::Confirmation {
                    title: definition.title.clone(),
                    target,
                    target_name: self.tool_called(target).await?.name().to_string(),
                },
            )));
        }
        let tool = self.tool_called(target).await?;
        self.execute_on_target(tool, definition, input).await
    }

    async fn call_all(
        &self,
        targets: &[NetworkId],
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        let mut results = Vec::new();
        for &id in targets {
            // Deleted since: it is not one of them any more.
            let Ok(target) = self.tools.get(id).await else {
                continue;
            };
            let name = target.name().to_string();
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
    ) -> Result<Vec<NetworkId>, BridgedCallError> {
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

    async fn tool_called(&self, target: NetworkId) -> Result<Arc<Tool>, BridgedCallError> {
        let tool = self.tools.get(target).await;
        tool.map_err(|error| error.to_string().into())
    }

    async fn execute_on_target(
        &self,
        target: Arc<Tool>,
        definition: &FunctionDefinition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        // One waiting for itself would never answer.
        if self.call_chain.contains(&target.network_id()) {
            return Err("it is already answering what led to this".into());
        }
        let Some(function) = target.function(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        let deadline = self
            .deadline
            .unwrap_or_else(|| Instant::now() + ANSWER_LIMIT);
        let target_as_it_calls = CallingFunction {
            tool: CallingTool {
                tool: target.clone(),
                call_chain: [self.call_chain.as_slice(), &[target.network_id()]].concat(),
                deadline: Some(deadline),
                ..self.clone()
            },
            decision_needed: Mutex::default(),
        };
        let executing = self
            .tools
            .with_node_by(deadline, target.clone(), async |node| {
                node.execute_call(function, input, &target_as_it_calls, deadline)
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

/// The code of a function as it calls the others. One that needs the person
/// to decide stops it, and nothing it did is kept: it is executed again
/// once they have.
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

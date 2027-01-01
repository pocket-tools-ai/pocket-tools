//! A call that needs the person to decide something fails having done nothing,
//! and is made again once they have. See `docs/bridged-calls.md`.

mod mutation_in_tools;
mod permissions;

pub(super) use mutation_in_tools::MutationInTools;
pub use permissions::{BridgedCallPermissions, CallTargets};

use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
    time::Instant,
};

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tool::{
    DefinitionHash, Tool, ToolId,
    api::{CallToOtherTools, CalledTool, CalledToolResult},
    queries_and_mutations::{
        CodeError, Definition, Mutation, OtherToolsError, Query, ReadByQuery, files_named_in,
    },
};
use tool_node::{CodeToRun, OtherTools, ToolNodeError};

use super::{
    ToolsRuntime, ToolsRuntimeError, followed_queries::FollowedQuery, locked, networks::HeldNode,
};

/// Of calls inside calls. Two tools may call each other, and this ends it.
const MAX_DEPTH: usize = 5;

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
    /// If they agree, the call is made again with it among the `confirmed`.
    Confirmation {
        title: String,
        change: ConfirmedChange,
        target_name: String,
    },
}

/// What the person said that is kept nowhere: whoever makes the call again says
/// it each time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PersonsDecisions {
    pub left_undecided: Vec<UndecidedCall>,
    pub allowed_for_now: Vec<AllowedForNow>,
    /// For this call only.
    pub confirmed: Vec<ConfirmedChange>,
}

/// The person was asked and left it for later: it goes to those granted already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UndecidedCall {
    pub caller: ToolId,
    pub definition_hash: DefinitionHash,
    pub call_targets: CallTargets,
}

/// Until the tool that calls is closed. Nothing is kept.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AllowedForNow {
    pub caller: ToolId,
    pub definition_hash: DefinitionHash,
    pub call_targets: CallTargets,
    pub targets: Vec<ToolId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmedChange {
    pub definition_hash: DefinitionHash,
    pub target: ToolId,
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

impl From<ToolsRuntimeError> for BridgedCallError {
    fn from(error: ToolsRuntimeError) -> Self {
        BridgedCallError::Failed(error.to_string())
    }
}

/// What a page asked for, and every call to other tools it leads to.
pub(super) struct Chain<'a> {
    pub(super) tools: &'a ToolsRuntime,
    pub(super) decisions: &'a PersonsDecisions,
    pub(super) deadline: Instant,
    /// None for a query, which calls nothing that writes.
    pub(super) mutation: Option<MutationInTools>,
    pub(super) following: Option<Arc<FollowedQuery>>,
    pub(super) page_of: ToolId,
    /// What was read in the tool whose page asked.
    pub(super) own_reads: &'a Mutex<BTreeSet<ReadByQuery>>,
    /// Every tool it reaches, on the version it had then: one that changes
    /// meanwhile waits for the chain to end.
    pub(super) held_nodes: Mutex<HashMap<ToolId, Arc<HeldNode>>>,
    /// Why its code was stopped.
    pub(super) decision_needed: Mutex<Option<Box<DecisionNeeded>>>,
}

/// A tool whose code runs, as the one that calls others.
struct CallingTool<'a> {
    chain: &'a Chain<'a>,
    tool: &'a Arc<Tool>,
    /// What it was given.
    input: &'a Value,
    depth: usize,
}

impl Chain<'_> {
    pub(super) async fn query(
        &self,
        tool: &Arc<Tool>,
        query: &Query,
        input: &Value,
        depth: usize,
    ) -> Result<Value, BridgedCallError> {
        let tool_id = tool.id();
        let in_mutation = self
            .mutation
            .as_ref()
            .and_then(|mutation| mutation.tool(tool_id));
        let writes = in_mutation.as_ref().map(|written| &written.writes);
        let held = self.hold_node(tool).await?;
        if let Some(following) = &self.following
            && tool_id != self.page_of
        {
            following.keep_open(self.tools, tool_id).await;
        }
        let note = |read| {
            if tool_id == self.page_of {
                locked(self.own_reads).insert(read);
            } else if let Some(following) = &self.following {
                following.note(tool_id, read);
            }
        };
        let calling_tool = CallingTool {
            chain: self,
            tool,
            input,
            depth,
        };
        let texts = tool.texts_for(&self.tools.preferred_languages());
        let code = CodeToRun {
            input,
            other_tools: &calling_tool,
            texts: &texts,
            deadline: self.deadline,
        };
        let output = held.node.run_query(query, code, writes, &note).await;
        self.output_of_code(output)
    }

    /// What it writes is published with the rest, by `publish`. If it fails,
    /// nothing of it is, nor of what it called.
    pub(super) async fn mutate(
        &self,
        tool: &Arc<Tool>,
        mutation: &Mutation,
        input: &Value,
        depth: usize,
    ) -> Result<Value, BridgedCallError> {
        let Some(in_tools) = &self.mutation else {
            return Err("a query can't call a mutation".into());
        };
        let checkpoint = in_tools.checkpoint()?;
        let written = match in_tools.tool(tool.id()) {
            Some(written) => written,
            None => in_tools.add_tool(tool.id(), self.hold_node(tool).await?)?,
        };
        let calling_tool = CallingTool {
            chain: self,
            tool,
            input,
            depth,
        };
        let texts = tool.texts_for(&self.tools.preferred_languages());
        let code = CodeToRun {
            input,
            other_tools: &calling_tool,
            texts: &texts,
            deadline: self.deadline,
        };
        let running =
            written
                .held
                .node
                .run_mutation(mutation, code, in_tools.files(), &written.writes);
        let output = self.output_of_code(running.await);
        if output.is_err() {
            in_tools.go_back_to(checkpoint)?;
        }
        output
    }

    pub(super) async fn publish(&self, output: Value) -> Result<Value, BridgedCallError> {
        match &self.mutation {
            Some(mutation) => mutation.publish(output).await,
            None => Ok(output),
        }
    }

    async fn hold_node(&self, tool: &Arc<Tool>) -> Result<Arc<HeldNode>, BridgedCallError> {
        if let Some(held) = locked(&self.held_nodes).get(&tool.id()) {
            return Ok(held.clone());
        }
        let held = self.tools.hold_node_by(self.deadline, tool.clone()).await?;
        let held = Arc::new(held.ok_or("it took too long to answer")?);
        locked(&self.held_nodes).insert(tool.id(), held.clone());
        Ok(held)
    }

    async fn running_tool(&self, tool_id: ToolId) -> Result<Arc<Tool>, ToolsRuntimeError> {
        let held = locked(&self.held_nodes).get(&tool_id).cloned();
        match held {
            Some(held) => Ok(held.tool.clone()),
            None => self.tools.compiled_tool(tool_id).await,
        }
    }

    fn output_of_code(
        &self,
        output: Result<Value, ToolNodeError>,
    ) -> Result<Value, BridgedCallError> {
        match output {
            Ok(output) => Ok(output),
            Err(ToolNodeError::Code(CodeError::Stopped)) => {
                // Left there: every code that led to this is stopped too.
                let needed = locked(&self.decision_needed).clone();
                let needed = needed.expect("only this stops the code");
                Err(BridgedCallError::DecisionNeeded(needed))
            }
            Err(error) => Err(error.to_string().into()),
        }
    }
}

impl OtherTools for CallingTool<'_> {
    fn call<'a>(
        &'a self,
        call: CallToOtherTools,
        definition: &'a Definition,
    ) -> BoxFuture<'a, Result<Value, OtherToolsError>> {
        Box::pin(async move {
            self.call_others(call, definition)
                .await
                .map_err(|error| match error {
                    BridgedCallError::Failed(why) => OtherToolsError::Failed(why),
                    BridgedCallError::DecisionNeeded(needed) => {
                        *locked(&self.chain.decision_needed) = Some(needed);
                        OtherToolsError::Stop
                    }
                })
        })
    }
}

impl CallingTool<'_> {
    async fn call_others(
        &self,
        call: CallToOtherTools,
        definition: &Definition,
    ) -> Result<Value, BridgedCallError> {
        if self.depth == MAX_DEPTH {
            return Err("too many tools call each other for this".into());
        }
        if let Some(following) = &self.chain.following {
            following.note_it_calls_others();
        }
        // It could make one up, and have another tool give it what is there.
        if !files_named_in(call.input()).is_subset(&files_named_in(self.input)) {
            return Err("its input names a file that this code was not given".into());
        }
        let call_targets = match &call {
            CallToOtherTools::QueryTool { options, .. }
            | CallToOtherTools::MutateTool { options, .. } => {
                options.tool.map_or(CallTargets::One, CallTargets::Only)
            }
            CallToOtherTools::QueryTools { .. } => CallTargets::All,
        };
        let targets = self.targets_to_call(definition, call_targets).await?;
        let Some(&first) = targets.first() else {
            return Ok(call.result_when_no_tool_answers()?);
        };
        match &call {
            CallToOtherTools::QueryTool { input, .. } => {
                let target = self.chain.running_tool(first).await?;
                self.query_target(&target, definition, input).await
            }
            CallToOtherTools::QueryTools { input, .. } => {
                self.query_targets(&targets, definition, input).await
            }
            CallToOtherTools::MutateTool { input, .. } => {
                self.mutate_target(first, definition, input).await
            }
        }
    }

    async fn query_target(
        &self,
        target: &Arc<Tool>,
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        let Some(query) = target.query_for_other_tools(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        self.chain.query(target, query, input, self.depth + 1).await
    }

    async fn query_targets(
        &self,
        targets: &[ToolId],
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        let tools = self.chain.tools;
        let preferred = tools.preferred_languages();
        let mut results = Vec::new();
        for &id in targets {
            // Deleted since.
            let Ok(target) = self.chain.running_tool(id).await else {
                continue;
            };
            let result = match self.query_target(&target, definition, input).await {
                Ok(output) => Ok(output),
                Err(BridgedCallError::Failed(why)) => Err(why),
                Err(needed) => return Err(needed),
            };
            let name = target.name_for(&preferred).to_string();
            let tool = CalledTool { id, name };
            results.push(CalledToolResult { tool, result });
        }
        Ok(json!(results))
    }

    async fn mutate_target(
        &self,
        target: ToolId,
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, BridgedCallError> {
        let tools = self.chain.tools;
        let target_tool = self.chain.running_tool(target).await?;
        let change = ConfirmedChange {
            definition_hash: definition.hash,
            target,
        };
        if definition.is_destructive() && !self.chain.decisions.confirmed.contains(&change) {
            let preferred = tools.preferred_languages();
            return Err(BridgedCallError::DecisionNeeded(Box::new(
                DecisionNeeded::Confirmation {
                    title: self.tool.title_for(&preferred, definition).to_string(),
                    change,
                    target_name: target_tool.name_for(&preferred).to_string(),
                },
            )));
        }
        let Some(mutation) = target_tool.mutation_for_other_tools(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        self.chain
            .mutate(&target_tool, mutation, input, self.depth + 1)
            .await
    }

    async fn targets_to_call(
        &self,
        definition: &Definition,
        call_targets: CallTargets,
    ) -> Result<Vec<ToolId>, BridgedCallError> {
        let permissions = self
            .chain
            .tools
            .permissions_of_call(self.tool, definition)
            .await;
        let targets_to_call = permissions.targets_to_call(call_targets);
        let this_call = UndecidedCall {
            caller: permissions.caller,
            definition_hash: permissions.definition_hash,
            call_targets,
        };
        let allowed_now = self.chain.decisions.allowed_for_now.iter().find(|allowed| {
            allowed.caller == this_call.caller
                && allowed.definition_hash == this_call.definition_hash
                && allowed.call_targets == call_targets
        });
        if let Some(allowed) = allowed_now {
            return Ok(allowed.targets.clone());
        }
        if self.chain.decisions.left_undecided.contains(&this_call)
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
}

#[cfg(test)]
mod tests;

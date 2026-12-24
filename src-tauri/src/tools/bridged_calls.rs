//! A bridged call: one of the person's tools calls another, through the
//! app. Which may is the person's to say: see `permissions` and `docs/bridged-calls.md`.

mod permissions;

pub use permissions::BridgedCallPermissions;

use std::{sync::Arc, time::Duration};

use futures::future::BoxFuture;
use serde::Serialize;
use serde_json::{Value, json};
use tool::{NetworkId, Tool, api::OtherToolsCall, mcp::Definition};
use tool_node::AnswerOtherToolsCalls;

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
    /// Which tools may answer. Said with `set_bridged_call_permissions`, before
    /// saying yes.
    DecidePermissions { permissions: BridgedCallPermissions },
    /// Whether `target` may do this now.
    ConfirmChange { title: String, target: NetworkId },
}

/// The window showing the tool that calls, where the person decides.
pub trait CallerWindow: Send + Sync {
    /// Whether the call resumes: not if they close it without deciding.
    fn pause_call(&self, paused_for: PausedFor) -> BoxFuture<'_, bool>;
}

/// A tool as it calls the others: from its page, or from the code of a
/// definition as it answers another call.
#[derive(Clone)]
pub struct Caller {
    tools: Tools,
    tool: Arc<Tool>,
    window: Arc<dyn CallerWindow>,
    /// The tools that are answering down to this one: none for a page.
    answering: Vec<NetworkId>,
}

impl Caller {
    pub fn page(tools: &Tools, tool: Arc<Tool>, window: Arc<dyn CallerWindow>) -> Self {
        Caller {
            tools: tools.clone(),
            tool,
            window,
            answering: Vec::new(),
        }
    }

    pub async fn call(&self, call: OtherToolsCall) -> Result<Value, String> {
        let definition = self.tool.definition_called(&call)?;
        if !definition.is_read_only() && !self.answering.is_empty() {
            return Err("only a tool's page can call what writes".into());
        }
        if self.answering.len() == MAX_DEPTH {
            return Err("too many tools call each other for this".into());
        }
        match &call {
            OtherToolsCall::CallOne { input, .. } => self.call_one(definition, input).await,
            OtherToolsCall::CallAll { input, .. } => self.call_all(definition, input).await,
        }
    }

    async fn call_one(&self, definition: &Definition, input: &Value) -> Result<Value, String> {
        let permissions = self.permissions_once_decided(definition, true).await;
        let answering = permissions
            .map(|permissions| permissions.answering)
            .unwrap_or_default();
        let Some(&target) = answering.first() else {
            return Err("no other tool answers this".into());
        };
        if definition.is_destructive() {
            self.confirm(definition, target).await?;
        }
        let tool = self.tool_info(target).await?;
        let output = self.bridge(target, definition, input).await?;
        Ok(json!({ "tool": tool, "output": output }))
    }

    async fn call_all(&self, definition: &Definition, input: &Value) -> Result<Value, String> {
        let permissions = self.permissions_once_decided(definition, false).await;
        let mut answers = Vec::new();
        for target in permissions
            .map(|permissions| permissions.answering)
            .unwrap_or_default()
        {
            let tool = self.tool_info(target).await?;
            answers.push(match self.bridge(target, definition, input).await {
                Ok(output) => json!({ "tool": tool, "output": output }),
                Err(error) => json!({ "tool": tool, "error": error }),
            });
        }
        Ok(json!(answers))
    }

    /// The permissions as the person leaves them, asked first if there is something
    /// to decide; none if they close it without deciding. One question at a
    /// time: what they say to one may settle the next.
    async fn permissions_once_decided(
        &self,
        definition: &Definition,
        only_one: bool,
    ) -> Option<BridgedCallPermissions> {
        let permissions = self.permissions(definition, only_one).await;
        if !self.tools.is_undecided(&permissions) {
            return Some(permissions);
        }
        let _paused = self.tools.bridged_call_paused.lock().await;
        let permissions = self.permissions(definition, only_one).await;
        if !self.tools.is_undecided(&permissions) {
            return Some(permissions);
        }
        let paused_for = PausedFor::DecidePermissions { permissions };
        if !self.window.pause_call(paused_for).await {
            return None;
        }
        Some(self.permissions(definition, only_one).await)
    }

    async fn permissions(&self, definition: &Definition, only_one: bool) -> BridgedCallPermissions {
        let tools = &self.tools;
        tools
            .permissions_of_call(&self.tool, definition, only_one)
            .await
    }

    async fn confirm(&self, definition: &Definition, target: NetworkId) -> Result<(), String> {
        let paused_for = PausedFor::ConfirmChange {
            title: definition.title.clone(),
            target,
        };
        let _paused = self.tools.bridged_call_paused.lock().await;
        if !self.window.pause_call(paused_for).await {
            return Err("the person did not allow it".into());
        }
        Ok(())
    }

    /// What the caller hears of the tool that answers.
    async fn tool_info(&self, target: NetworkId) -> Result<Value, String> {
        let tool = self.tools.get(target).await.map_err(as_text)?;
        Ok(json!({ "id": target, "name": tool.name() }))
    }

    /// Has `target` answer, and gives its output.
    async fn bridge(
        &self,
        target: NetworkId,
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, String> {
        // One waiting for itself would never answer.
        if self.answering.contains(&target) {
            return Err("it is already answering what led to this".into());
        }
        let tool = self.tools.get(target).await.map_err(as_text)?;
        let Some(exposed) = tool.exposed_definition(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        let its_own_calls = Caller {
            tool: tool.clone(),
            answering: [self.answering.as_slice(), &[target]].concat(),
            ..self.clone()
        };
        let answering = self.tools.with_node(tool.clone(), async |node| {
            node.execute_call(exposed, input, &its_own_calls).await
        });
        // One that writes is never left halfway.
        let answered = if definition.is_read_only() {
            let answered = tokio::time::timeout(ANSWER_LIMIT, answering).await;
            answered.map_err(|_| "it took too long to answer")?
        } else {
            answering.await
        };
        answered.map_err(as_text)?.map_err(as_text)
    }
}

fn as_text(error: impl std::error::Error) -> String {
    error.to_string()
}

impl AnswerOtherToolsCalls for Caller {
    fn answer(&self, call: OtherToolsCall) -> BoxFuture<'_, Result<Value, String>> {
        Box::pin(self.call(call))
    }
}

#[cfg(test)]
mod tests;

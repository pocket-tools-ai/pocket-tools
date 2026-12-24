//! Answering a call another tool makes, from this tool's data: see
//! `docs/bridged-calls.md`.

use futures::future::BoxFuture;
use serde_json::Value;
use tool::mcp::ExposedDefinition;
use tool_store::{Call, HostCall, call_definition};

use crate::{ToolNode, ToolNodeError};

/// Calls to the person's other tools, for the code of a definition to make
/// its own. A node is one tool's, and knows of no other. What fails is
/// thrown in the code.
pub trait BridgedCalls: Sync {
    fn call_one(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, String>>;
    fn call_all(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, String>>;
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// What becomes of the operations the code creates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writes {
    Published,
    /// Checked against the tool's rules as if they were to be published,
    /// and dropped: for a tool being tried in the tool editor.
    OnlyChecked,
}

impl ToolNode {
    /// Runs the code of `definition` on this tool's data and gives its
    /// output, once what it writes is published, all of it or nothing.
    // The definition is given apart from the node's own tool: the tool
    // editor tries one that no version has yet.
    pub async fn answer_bridged_call(
        &self,
        definition: &ExposedDefinition,
        input: &Value,
        bridged_calls: &dyn BridgedCalls,
        writes: Writes,
    ) -> Result<Value, ToolNodeError> {
        let (output, create_operations) = self.call_definition(definition, input, bridged_calls)?;
        for create_operation in &create_operations {
            self.check(create_operation)?;
        }
        if writes == Writes::Published {
            for create_operation in create_operations {
                self.answer(Call::Host(create_operation)).await?;
            }
        }
        Ok(output)
    }

    /// The code runs to its end, waiting for what it reads. On a thread of
    /// its own: each tool it calls runs its own code inside this one's,
    /// which an ordinary thread has no stack for.
    fn call_definition(
        &self,
        definition: &ExposedDefinition,
        input: &Value,
        bridged_calls: &dyn BridgedCalls,
    ) -> Result<(Value, Vec<HostCall>), ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let read = |call: Call| match call {
            Call::Host(HostCall::CallOne { name, input }) => {
                runtime.block_on(bridged_calls.call_one(name, input))
            }
            Call::Host(HostCall::CallAll { name, input }) => {
                runtime.block_on(bridged_calls.call_all(name, input))
            }
            call => runtime
                .block_on(self.answer(call))
                .map_err(|error| error.to_string()),
        };
        tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                let called = std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || call_definition(definition, input, &read))
                    .map_err(ToolNodeError::spawn)?
                    .join()
                    .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked));
                Ok(called?)
            })
        })
    }

    fn check(&self, create_operation: &HostCall) -> Result<(), ToolNodeError> {
        if let HostCall::CreateOperation {
            topic_id,
            op_type,
            payload,
            ..
        } = create_operation
        {
            let author = self.author();
            self.store
                .draft(topic_id, &author, op_type, payload.clone(), Vec::new())?;
        }
        Ok(())
    }
}

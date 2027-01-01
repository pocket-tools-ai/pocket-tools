//! See `docs/bridged-calls.md`.

use std::time::Instant;

use futures::future::BoxFuture;
use serde_json::Value;
use tool::{
    ToolTexts,
    api::{CallToOtherTools, NodeCall},
    functions::{ExecutedCall, OperationToCreate, OtherToolsError, ToolFunction},
};

use crate::{ToolNode, ToolNodeError};

/// A node knows of no other tool, so whoever executes the call gives them.
pub trait OtherTools: Sync {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, OtherToolsError>>;
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// A thread of its own: each tool the code calls runs its code inside this
/// one's, which an ordinary thread has no stack for.
pub(crate) fn on_thread_for_code<T: Send>(
    run: impl FnOnce() -> T + Send,
) -> Result<T, ToolNodeError> {
    tokio::task::block_in_place(|| {
        std::thread::scope(|scope| {
            let running = std::thread::Builder::new()
                .stack_size(STACK_BYTES)
                .spawn_scoped(scope, run)
                .map_err(ToolNodeError::spawn)?;
            Ok(running
                .join()
                .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked)))
        })
    })
}

impl ToolNode {
    /// Publishes all the code writes, or nothing. `deadline` is for the code:
    /// publishing is never cut short.
    pub async fn execute_call(
        &self,
        function: &ToolFunction,
        input: &Value,
        other_tools: &dyn OtherTools,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<Value, ToolNodeError> {
        let ExecutedCall {
            output,
            operations_to_create,
        } = self.run_code(function, input, other_tools, texts, deadline)?;
        for operation in &operations_to_create {
            self.check_can_create(operation)?;
        }
        for operation in operations_to_create {
            self.answer(NodeCall::Host(operation.into())).await?;
        }
        Ok(output)
    }

    fn run_code(
        &self,
        function: &ToolFunction,
        input: &Value,
        other_tools: &dyn OtherTools,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<ExecutedCall, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let node = |call: NodeCall| {
            let answered = runtime.block_on(self.answer(call));
            answered.map_err(|error| error.to_string())
        };
        let other_tools = |call: CallToOtherTools| runtime.block_on(other_tools.call(call));
        Ok(on_thread_for_code(|| {
            function.execute(input, &node, &other_tools, texts, deadline)
        })??)
    }

    fn check_can_create(&self, operation: &OperationToCreate) -> Result<(), ToolNodeError> {
        let OperationToCreate {
            topic_id,
            op_type,
            payload,
        } = operation;
        let author = self.author();
        self.store
            .validate_op_to_write(topic_id, &author, op_type, payload.clone(), Vec::new())?;
        self.get_open_topic(topic_id)?.check_may_write()
    }
}

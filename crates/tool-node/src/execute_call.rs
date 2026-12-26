//! Executing a call to a function of this tool, on its data: see
//! `docs/bridged-calls.md`.

use std::time::Instant;

use futures::future::BoxFuture;
use serde_json::Value;
use tool::{
    api::{CallToOtherTools, NodeCall},
    functions::{ExecutedCall, OperationToCreate, OtherToolsError, ToolFunction},
};

use crate::{
    ToolNode, ToolNodeError,
    api::{TopicOrSpace, topic_or_space},
};

/// The person's other tools, for the code of a function to call: a node is
/// one tool's, and knows of no other.
pub trait OtherTools: Sync {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, OtherToolsError>>;
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

impl ToolNode {
    /// Runs the code of `function` on this tool's data and gives its
    /// output, once what it writes is published, all of it or nothing. The
    /// code has until `deadline` to return: publishing is never cut short.
    pub async fn execute_call(
        &self,
        function: &ToolFunction,
        input: &Value,
        other_tools: &dyn OtherTools,
        deadline: Instant,
    ) -> Result<Value, ToolNodeError> {
        let ExecutedCall {
            output,
            operations_to_create,
        } = self.run_code(function, input, other_tools, deadline)?;
        for operation in &operations_to_create {
            self.check_can_create(operation)?;
        }
        for operation in operations_to_create {
            self.answer(NodeCall::Host(operation.into())).await?;
        }
        Ok(output)
    }

    /// The code runs to its end, waiting for what it reads. On a thread of
    /// its own: each tool it calls runs its own code inside this one's,
    /// which an ordinary thread has no stack for.
    fn run_code(
        &self,
        function: &ToolFunction,
        input: &Value,
        other_tools: &dyn OtherTools,
        deadline: Instant,
    ) -> Result<ExecutedCall, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let node = |call: NodeCall| {
            let answered = runtime.block_on(self.answer(call));
            answered.map_err(|error| error.to_string())
        };
        let other_tools = |call: CallToOtherTools| runtime.block_on(other_tools.call(call));
        tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                let called = std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || {
                        function.execute(input, &node, &other_tools, deadline)
                    })
                    .map_err(ToolNodeError::spawn)?
                    .join()
                    .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked));
                Ok(called?)
            })
        })
    }

    /// Whether it would be published: the rules accept it, and in a private
    /// topic this device may write.
    fn check_can_create(&self, operation: &OperationToCreate) -> Result<(), ToolNodeError> {
        let OperationToCreate {
            topic_id,
            op_type,
            payload,
        } = operation;
        let author = self.author();
        self.store
            .validate_op_to_write(topic_id, &author, op_type, payload.clone(), Vec::new())?;
        match topic_or_space(self, topic_id)? {
            TopicOrSpace::Space(space) => space.check_may_write(),
            TopicOrSpace::Topic(_) => Ok(()),
        }
    }
}

//! Executing a call to a function of this tool, on its data: see
//! `docs/bridged-calls.md`.

use futures::future::BoxFuture;
use serde_json::Value;
use tool::{
    api::{CallToOtherTools, NodeCall},
    functions::{ExecutedCall, OperationToCreate, ToolFunction},
};

use crate::{ToolNode, ToolNodeError};

/// The person's other tools, for the code of a function to call: a node is
/// one tool's, and knows of no other. What fails is thrown in the code.
pub trait OtherTools: Sync {
    fn call(&self, call: CallToOtherTools) -> BoxFuture<'_, Result<Value, String>>;
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

impl ToolNode {
    /// Runs the code of `function` on this tool's data and gives its
    /// output, once what it writes is published, all of it or nothing.
    pub async fn execute_call(
        &self,
        function: &ToolFunction,
        input: &Value,
        other_tools: &dyn OtherTools,
    ) -> Result<Value, ToolNodeError> {
        let ExecutedCall {
            output,
            operations_to_create,
        } = self.run_code(function, input, other_tools)?;
        for operation in &operations_to_create {
            self.check_against_rules(operation)?;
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
                    .spawn_scoped(scope, || function.execute(input, &node, &other_tools))
                    .map_err(ToolNodeError::spawn)?
                    .join()
                    .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked));
                Ok(called?)
            })
        })
    }

    fn check_against_rules(&self, operation: &OperationToCreate) -> Result<(), ToolNodeError> {
        let OperationToCreate {
            topic_id,
            op_type,
            payload,
        } = operation;
        let author = self.author();
        self.store
            .draft(topic_id, &author, op_type, payload.clone(), Vec::new())?;
        Ok(())
    }
}

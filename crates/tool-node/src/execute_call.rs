//! Executing a call to a definition this tool exposes, on its data: see
//! `docs/bridged-calls.md`.

use futures::future::BoxFuture;
use serde_json::Value;
use tool::{
    api::{Call, HostCall, OtherToolsCall},
    mcp::{self, ExposedDefinition},
};

use crate::{ToolNode, ToolNodeError};

/// Answers what the code of a definition calls on the person's other tools:
/// a node is one tool's, and knows of no other. What fails is thrown in the
/// code.
pub trait AnswerOtherToolsCalls: Sync {
    fn answer(&self, call: OtherToolsCall) -> BoxFuture<'_, Result<Value, String>>;
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

impl ToolNode {
    /// Runs the code of `definition` on this tool's data and gives its
    /// output, once what it writes is published, all of it or nothing.
    pub async fn execute_call(
        &self,
        definition: &ExposedDefinition,
        input: &Value,
        other_tools: &dyn AnswerOtherToolsCalls,
    ) -> Result<Value, ToolNodeError> {
        let (output, create_operations) = self.run_code(definition, input, other_tools)?;
        for create_operation in &create_operations {
            self.check(create_operation)?;
        }
        for create_operation in create_operations {
            self.answer(Call::Host(create_operation)).await?;
        }
        Ok(output)
    }

    /// The code runs to its end, waiting for what it reads. On a thread of
    /// its own: each tool it calls runs its own code inside this one's,
    /// which an ordinary thread has no stack for.
    fn run_code(
        &self,
        definition: &ExposedDefinition,
        input: &Value,
        other_tools: &dyn AnswerOtherToolsCalls,
    ) -> Result<(Value, Vec<HostCall>), ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let answer = |call: Call| {
            let answered = runtime.block_on(self.answer(call));
            answered.map_err(|error| error.to_string())
        };
        let answer_other_tools = |call: OtherToolsCall| runtime.block_on(other_tools.answer(call));
        tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                let called = std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || {
                        mcp::execute_call(definition, input, &answer, &answer_other_tools)
                    })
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

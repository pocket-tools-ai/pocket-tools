//! Answering what another tool asks, from this tool's data: see
//! `docs/connections.md`.

use std::cell::Cell;

use futures::future::BoxFuture;
use serde_json::{Value, json};
use tool::mcp::{Answer, RunError};
use tool_store::{Call, HostCall, ProposedOperation, Ran, run_answer};

use crate::{ToolNode, ToolNodeError};

/// The person's other tools, for the code that answers to ask them. A node
/// is one tool's, and knows of no other.
pub trait ToolCaller: Sync {
    fn call_one(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, CallFailed>>;
    fn call_all(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, CallFailed>>;
}

/// For code that is run with no other tool to ask.
pub struct CallsNobody;

impl ToolCaller for CallsNobody {
    fn call_one(&self, _: String, _: Value) -> BoxFuture<'_, Result<Value, CallFailed>> {
        Box::pin(async { Ok(Value::Null) })
    }

    fn call_all(&self, _: String, _: Value) -> BoxFuture<'_, Result<Value, CallFailed>> {
        Box::pin(async { Ok(json!([])) })
    }
}

pub enum CallFailed {
    /// Thrown in the code that asks, which may go on without it.
    Refused(String),
    /// The person has to decide something first. Whatever the code does
    /// next, nothing it wants is written.
    Waiting,
}

const STACK_BYTES: usize = 8 * 1024 * 1024;

/// What becomes of the operations the code asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writes {
    Published,
    /// Checked against the tool's rules as if they were to be published,
    /// and dropped: for a tool being tried in the tool editor.
    OnlyChecked,
}

#[derive(thiserror::Error, Debug)]
pub enum AnswerError {
    #[error(transparent)]
    Run(#[from] RunError),
    #[error("the person has to decide something first")]
    Waiting,
    #[error("the code that answers could not start: {0}")]
    Thread(std::io::Error),
    #[error("it could not write what was asked: {0}")]
    Write(#[from] ToolNodeError),
}

impl ToolNode {
    /// Runs the code of `answer` on this tool's data and gives its output,
    /// once what it writes is published, all of it or nothing.
    // The answer is given apart from the node's own tool: the tool editor
    // tries one that no version has yet.
    pub async fn answer_question(
        &self,
        answer: &Answer,
        input: &Value,
        others: &dyn ToolCaller,
        writes: Writes,
    ) -> Result<Value, AnswerError> {
        let Ran { output, proposed } = self.run_answer(answer, input, others)?;
        self.check(&proposed)?;
        if writes == Writes::Published {
            self.publish_all(proposed).await?;
        }
        Ok(output)
    }

    /// The code runs to its end, waiting for what it reads. On a thread of
    /// its own: each tool it asks runs its own code inside this one's, which
    /// an ordinary thread has no stack for.
    fn run_answer(
        &self,
        answer: &Answer,
        input: &Value,
        others: &dyn ToolCaller,
    ) -> Result<Ran, AnswerError> {
        let runtime = tokio::runtime::Handle::current();
        tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || self.run_here(answer, input, others, &runtime))
                    .map_err(AnswerError::Thread)?
                    .join()
                    .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked))
            })
        })
    }

    fn run_here(
        &self,
        answer: &Answer,
        input: &Value,
        others: &dyn ToolCaller,
        runtime: &tokio::runtime::Handle,
    ) -> Result<Ran, AnswerError> {
        let waiting = Cell::new(false);
        let read = |call: Call| {
            let asked = match call {
                Call::Host(HostCall::CallOne { name, input }) => others.call_one(name, input),
                Call::Host(HostCall::CallAll { name, input }) => others.call_all(name, input),
                call => {
                    let answered = runtime.block_on(self.answer(call));
                    return answered.map_err(|error| error.to_string());
                }
            };
            runtime.block_on(asked).map_err(|failed| match failed {
                CallFailed::Refused(why) => why,
                CallFailed::Waiting => {
                    waiting.set(true);
                    AnswerError::Waiting.to_string()
                }
            })
        };
        let ran = run_answer(answer, input, &read);
        if waiting.get() {
            return Err(AnswerError::Waiting);
        }
        Ok(ran?)
    }

    fn check(&self, proposed: &[ProposedOperation]) -> Result<(), ToolNodeError> {
        for operation in proposed {
            self.store.draft(
                &operation.topic_id,
                &self.author(),
                &operation.op_type,
                operation.payload.clone(),
                Vec::new(),
            )?;
        }
        Ok(())
    }

    async fn publish_all(&self, proposed: Vec<ProposedOperation>) -> Result<(), ToolNodeError> {
        for operation in proposed {
            self.answer(Call::Host(HostCall::CreateOperation {
                topic_id: operation.topic_id,
                op_type: operation.op_type,
                payload: operation.payload,
                options: Default::default(),
            }))
            .await?;
        }
        Ok(())
    }
}

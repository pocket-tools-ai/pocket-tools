//! See `docs/queries-and-mutations.md`.

mod unpublished_writes;

pub use unpublished_writes::{
    Checkpoint, CreationOrder, UnpublishedWrites, WritesOfNode, publish_in_order,
};

use std::time::Instant;

use futures::future::BoxFuture;
use serde_json::{Value, json};
use tool::{
    ToolTexts,
    api::{CallToOtherTools, InputFile, NodeCall},
    queries_and_mutations::{
        BlobToStore, BytesOfBlob, CallOfMutation, Definition, Mutation, OtherToolsError, Query,
        ReadByQuery, Surroundings, files_named_in,
    },
};

use crate::{ToolNode, ToolNodeError};

/// A node knows of no other tool, so whoever runs the code gives them.
pub trait OtherTools: Sync {
    fn call<'a>(
        &'a self,
        call: CallToOtherTools,
        definition: &'a Definition,
    ) -> BoxFuture<'a, Result<Value, OtherToolsError>>;
}

#[derive(Clone, Copy)]
pub struct CodeToRun<'a> {
    pub input: &'a Value,
    pub other_tools: &'a dyn OtherTools,
    pub texts: &'a ToolTexts,
    /// For the code: publishing what it wrote is never cut short.
    pub deadline: Instant,
}

const STACK_BYTES: usize = 32 * 1024 * 1024;

impl CodeToRun<'_> {
    /// On a thread of its own: each query and each tool the code calls
    /// runs inside it, which an ordinary thread has no stack for.
    fn run<T: Send>(
        &self,
        node: &ToolNode,
        code: impl FnOnce(&Value, Surroundings) -> T + Send,
    ) -> Result<T, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let other_tools = |call: CallToOtherTools, definition: &Definition| {
            runtime.block_on(self.other_tools.call(call, definition))
        };
        let surroundings = Surroundings {
            own_queries: node.tool().queries(),
            other_tools: &other_tools,
            texts: self.texts,
            deadline: self.deadline,
        };
        tokio::task::block_in_place(|| {
            std::thread::scope(|scope| {
                let running = std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || code(self.input, surroundings))
                    .map_err(ToolNodeError::spawn)?;
                Ok(running
                    .join()
                    .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked)))
            })
        })
    }
}

impl ToolNode {
    /// `note` is told what it reads. With `writes`, it also reads what a
    /// mutation has written and not published yet.
    pub async fn run_query(
        &self,
        query: &Query,
        code: CodeToRun<'_>,
        writes: Option<&UnpublishedWrites>,
        note: &(dyn Fn(ReadByQuery) + Sync),
    ) -> Result<Value, ToolNodeError> {
        let answer = async |call| {
            let answered = match writes {
                Some(writes) => writes.answer(self, call).await,
                None => self.answer(call).await,
            };
            answered.map_err(|error| error.to_string())
        };
        self.run_query_answered_by(query, code, note, answer).await
    }

    /// For whoever lets the query read only some of what this device has.
    pub async fn run_query_answered_by(
        &self,
        query: &Query,
        code: CodeToRun<'_>,
        note: &(dyn Fn(ReadByQuery) + Sync),
        answer: impl AsyncFn(NodeCall) -> Result<Value, String> + Sync,
    ) -> Result<Value, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let node = |call: NodeCall| runtime.block_on(answer(call));
        Ok(code.run(self, |input, surroundings| {
            query.execute(input, &node, note, surroundings)
        })??)
    }

    /// Leaves in `writes` what it writes, for `publish_in_order`.
    pub async fn run_mutation(
        &self,
        mutation: &Mutation,
        code: CodeToRun<'_>,
        files: &[InputFile],
        writes: &UnpublishedWrites,
    ) -> Result<Value, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let answer = |call: CallOfMutation| {
            let answered = runtime.block_on(async {
                match call {
                    CallOfMutation::StoreBlob(BlobToStore { bytes, topic }) => {
                        let blob = blob_to_store(bytes, code.input, files)?;
                        Ok(json!(writes.store_blob(self, blob, topic)?))
                    }
                    CallOfMutation::ToNode(call) => writes.answer(self, call).await,
                }
            });
            answered.map_err(|error| error.to_string())
        };
        Ok(code.run(self, |input, surroundings| {
            mutation.execute(input, &answer, surroundings)
        })??)
    }
}

fn blob_to_store(
    bytes: BytesOfBlob,
    input: &Value,
    files: &[InputFile],
) -> Result<InputFile, ToolNodeError> {
    match bytes {
        BytesOfBlob::Given(given) => Ok(given),
        BytesOfBlob::InputFile(place) => {
            let is_named = files_named_in(input).contains(&place);
            let file = files.get(place).filter(|_| is_named);
            file.cloned().ok_or(ToolNodeError::NoSuchFile)
        }
    }
}

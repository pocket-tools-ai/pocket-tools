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
    api::{CallToOtherTools, HostCall, InputFile, NodeCall},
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

const STACK_BYTES: usize = 8 * 1024 * 1024;

impl CodeToRun<'_> {
    /// On a thread of its own: each tool the code calls runs its code inside
    /// this one's, which an ordinary thread has no stack for.
    fn run<T: Send>(
        &self,
        code: impl FnOnce(&Value, Surroundings) -> T + Send,
    ) -> Result<T, ToolNodeError> {
        let runtime = tokio::runtime::Handle::current();
        let other_tools = |call: CallToOtherTools, definition: &Definition| {
            runtime.block_on(self.other_tools.call(call, definition))
        };
        let surroundings = Surroundings {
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
            let answered = match (call, writes) {
                (NodeCall::Store(call), Some(writes)) => writes.answer_store_call(call),
                (call, _) => self.answer(call).await,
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
        Ok(code.run(|input, surroundings| query.execute(input, &node, note, surroundings))??)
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
                    CallOfMutation::StoreBlob(blob) => {
                        self.store_blob_of_mutation(blob, code.input, files).await
                    }
                    CallOfMutation::ToNode(call) => self.answer_mutation(call, writes).await,
                }
            });
            answered.map_err(|error| error.to_string())
        };
        Ok(code.run(|input, surroundings| mutation.execute(input, &answer, surroundings))??)
    }

    async fn store_blob_of_mutation(
        &self,
        BlobToStore { bytes, topic }: BlobToStore,
        input: &Value,
        files: &[InputFile],
    ) -> Result<Value, ToolNodeError> {
        let InputFile { bytes, mime } = match bytes {
            BytesOfBlob::Given(given) => given,
            BytesOfBlob::InputFile(place) => {
                let file = files
                    .get(place)
                    .filter(|_| files_named_in(input).contains(&place));
                file.ok_or(ToolNodeError::NoSuchFile)?.clone()
            }
        };
        Ok(json!(self.store_blob(bytes.0, &mime, topic).await?))
    }

    async fn answer_mutation(
        &self,
        call: NodeCall,
        writes: &UnpublishedWrites,
    ) -> Result<Value, ToolNodeError> {
        let call = match call {
            NodeCall::Store(call) => return writes.answer_store_call(call),
            NodeCall::Host(call) => call,
        };
        if let HostCall::CreateOperation {
            topic_id,
            op_type,
            payload,
            options,
        } = call
        {
            let topic = self.get_open_topic(&topic_id)?;
            topic.check_may_write()?;
            topic.check_can_name(&options.blobs).await?;
            return writes.create_operation(topic_id, op_type, payload, options.blobs);
        }
        let answer = self.answer(NodeCall::Host(call)).await?;
        // It may have subscribed to a topic.
        writes.follow_topics_of(self)?;
        Ok(answer)
    }
}

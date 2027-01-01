//! See `docs/queries-and-mutations.md`.

mod unpublished_writes;

use std::time::Instant;

use serde_json::{Value, json};
use tool::{
    ToolTexts,
    api::{HostCall, InputFile, NodeCall},
    queries_and_mutations::{CallOfMutation, QueryAnswer, StoreInputFile},
};

use crate::{ToolNode, ToolNodeError, execute_call::on_thread_for_code};
use unpublished_writes::UnpublishedWrites;

impl ToolNode {
    pub async fn run_query(
        &self,
        name: &str,
        input: &Value,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<QueryAnswer, ToolNodeError> {
        let answer = async |call| self.answer(call).await.map_err(|error| error.to_string());
        self.run_query_answered_by(name, input, texts, deadline, answer)
            .await
    }

    /// For whoever lets the query read only some of what this device has.
    pub async fn run_query_answered_by(
        &self,
        name: &str,
        input: &Value,
        texts: &ToolTexts,
        deadline: Instant,
        answer: impl AsyncFn(NodeCall) -> Result<Value, String> + Sync,
    ) -> Result<QueryAnswer, ToolNodeError> {
        let query = self.tool().queries().get(name);
        let query = query.ok_or_else(|| ToolNodeError::NoSuchCode(format!("queries/{name}.js")))?;
        let runtime = tokio::runtime::Handle::current();
        let node = |call: NodeCall| runtime.block_on(answer(call));
        Ok(on_thread_for_code(|| {
            query.execute(input, &node, texts, deadline)
        })??)
    }

    /// Publishes all the code writes, or nothing if it fails. `deadline` is for
    /// the code: publishing is never cut short. Whoever calls this makes sure
    /// that no other mutation runs.
    pub async fn run_mutation(
        &self,
        name: &str,
        input: &Value,
        files: &[InputFile],
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<Value, ToolNodeError> {
        let mutation = self.tool().mutations().get(name);
        let mutation =
            mutation.ok_or_else(|| ToolNodeError::NoSuchCode(format!("mutations/{name}.js")))?;
        let writes = UnpublishedWrites::on_a_copy_of(self)?;
        let runtime = tokio::runtime::Handle::current();
        let answer = |call: CallOfMutation| {
            let answered = runtime.block_on(async {
                match call {
                    CallOfMutation::StoreBlob(stored) => {
                        self.store_input_file(&stored, files).await
                    }
                    CallOfMutation::ToNode(call) => self.answer_mutation(call, &writes).await,
                }
            });
            answered.map_err(|error| error.to_string())
        };
        let output = on_thread_for_code(|| mutation.execute(input, &answer, texts, deadline))??;
        writes.publish(self, output).await
    }

    async fn store_input_file(
        &self,
        stored: &StoreInputFile,
        files: &[InputFile],
    ) -> Result<Value, ToolNodeError> {
        let file = files.get(stored.file);
        let file = file.ok_or_else(|| ToolNodeError::NoSuchCode("file in the input".into()))?;
        let hash = self
            .store_blob(file.bytes.0.clone(), &file.mime, stored.topic)
            .await?;
        Ok(json!(hash))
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

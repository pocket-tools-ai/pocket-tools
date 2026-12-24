use serde_json::{Value, json};
use tool::api::StoreCall;

use crate::{StoreError, ToolStore};

impl ToolStore {
    pub fn answer_store_call(&self, call: StoreCall) -> Result<Value, StoreError> {
        let logs = &self.logs;
        Ok(match call {
            StoreCall::ListTopics {} => json!(self.topics.subscribed()?),
            StoreCall::AllLogsForTopic { topic_id } => {
                json!(logs.all_logs_for_topic(&topic_id)?)
            }
            StoreCall::GetLog {
                topic_id,
                log_id,
                start,
                end,
            } => json!(logs.get_log(&topic_id, &log_id, start, end)?),
            StoreCall::GetLogByTimestamp {
                topic_id,
                log_id,
                start_timestamp,
                end_timestamp,
            } => json!(logs.get_log_by_timestamp(
                &topic_id,
                &log_id,
                start_timestamp,
                end_timestamp
            )?),
        })
    }
}

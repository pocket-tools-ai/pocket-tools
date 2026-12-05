mod agent;
mod http;
mod tools;

use std::future::Future;

pub use agent::ClaudeAgent;
use coding_agent::AgentError;
pub use http::HttpMessagesApi;
use serde_json::Value;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum ClientError {
    #[error("the API answered {status}: {message}")]
    Api { status: u16, message: String },
    #[error("the API could not be reached: {0}")]
    Network(String),
}

/// One call to Claude's Messages API: the request body in, the response body out.
pub trait MessagesApi {
    fn create(&self, body: &Value) -> impl Future<Output = Result<Value, ClientError>> + Send;
}

impl From<ClientError> for AgentError {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Api { status, message } => AgentError::Api { status, message },
            ClientError::Network(reason) => AgentError::Network(reason),
        }
    }
}

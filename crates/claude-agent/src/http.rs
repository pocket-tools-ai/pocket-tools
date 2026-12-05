use std::time::Duration;

use reqwest::StatusCode;
use serde_json::Value;

use crate::{ClientError, MessagesApi};

const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";
const API_VERSION: &str = "2026-10-21";
/// For the `fallbacks` and `context_management` fields of the request.
const BETAS: &str = "server-side-fallback-2026-07-01,context-management-2025-06-27";
/// One step of a change can take minutes when the model writes a lot.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
const RETRIES: u32 = 2;

pub struct HttpMessagesApi {
    client: reqwest::Client,
    api_key: String,
}

impl HttpMessagesApi {
    pub fn new(api_key: &str) -> Result<Self, ClientError> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|error| ClientError::Network(error.to_string()))?;
        Ok(HttpMessagesApi {
            client,
            api_key: api_key.to_string(),
        })
    }

    async fn post(&self, body: &Value) -> Result<Value, Failure> {
        let response = self
            .client
            .post(MESSAGES_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", API_VERSION)
            .header("anthropic-beta", BETAS)
            .json(body)
            .send()
            .await
            .map_err(|error| Failure::retryable(ClientError::Network(error.to_string())))?;

        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|seconds| seconds.parse().ok())
            .map(Duration::from_secs);
        let answer: Value = response
            .json()
            .await
            .map_err(|error| Failure::retryable(ClientError::Network(error.to_string())))?;
        if status.is_success() {
            return Ok(answer);
        }

        let error = ClientError::Api {
            status: status.as_u16(),
            message: answer["error"]["message"]
                .as_str()
                .unwrap_or("no message")
                .to_string(),
        };
        let overloaded = status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
        Err(Failure {
            error,
            retry: overloaded,
            retry_after,
        })
    }
}

struct Failure {
    error: ClientError,
    retry: bool,
    retry_after: Option<Duration>,
}

impl Failure {
    fn retryable(error: ClientError) -> Self {
        Failure {
            error,
            retry: true,
            retry_after: None,
        }
    }
}

impl MessagesApi for HttpMessagesApi {
    async fn create(&self, body: &Value) -> Result<Value, ClientError> {
        let mut attempt = 0;
        loop {
            match self.post(body).await {
                Ok(answer) => return Ok(answer),
                Err(failure) if failure.retry && attempt < RETRIES => {
                    let backoff = Duration::from_secs(2u64.pow(attempt));
                    tokio::time::sleep(failure.retry_after.unwrap_or(backoff)).await;
                    attempt += 1;
                }
                Err(failure) => return Err(failure.error),
            }
        }
    }
}

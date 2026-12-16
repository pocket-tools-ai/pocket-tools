//! The Supabase project the app keeps its relay in: every topic's logs in a
//! table, reached through the functions in `supabase/migrations`, and blobs in
//! a public bucket, each named by its hash and kept in the encoding the node
//! hands over and checks.

use std::{collections::BTreeMap, sync::Arc};

use base64::{Engine, display::Base64Display, engine::general_purpose::STANDARD as BASE64};
use bytes::Bytes;
use p2panda::Topic;
use reqwest::{StatusCode, header};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;
use tool::BlobHash;
use tool_relay::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, SeqNum, Synced,
    encoded_length, size_at_front,
};

const BUCKET: &str = "blobs";

#[derive(thiserror::Error, Debug)]
pub enum SupabaseError {
    #[error("supabase answered {status}: {answer}")]
    Refused { status: StatusCode, answer: String },
    #[error("the blob's encoding has no size")]
    NoSize,
    #[error("the blob's encoding is longer than a blob of its size has")]
    LongerThanItsSize,
}

/// One Supabase project, reached with its publishable key. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Supabase {
    url: String,
    key: String,
    http: reqwest::Client,
}

struct Base64(Vec<u8>);

impl Serialize for Base64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&Base64Display::new(&self.0, &BASE64))
    }
}

impl<'de> Deserialize<'de> for Base64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = BASE64.decode(text).map_err(serde::de::Error::custom)?;
        Ok(Base64(bytes))
    }
}

#[derive(Serialize, Deserialize)]
struct StoredOperation {
    log: AuthorLog,
    seq: SeqNum,
    header: Base64,
    body: Option<Base64>,
}

impl From<&RelayedOperation> for StoredOperation {
    fn from(operation: &RelayedOperation) -> Self {
        StoredOperation {
            log: operation.log(),
            seq: operation.seq(),
            header: Base64(operation.header_bytes()),
            body: operation.body_bytes().map(Base64),
        }
    }
}

impl StoredOperation {
    // Anyone may store anything at any place. A node counts as held the
    // place an operation's header names, so one kept at another place would
    // have it ask for the same row without end.
    fn operation_of_its_place(&self) -> Result<RelayedOperation, anyhow::Error> {
        let body = self.body.as_ref().map(|body| body.0.as_slice());
        let operation = RelayedOperation::from_bytes(&self.header.0, body)?;
        anyhow::ensure!(
            operation.log() == self.log && operation.seq() == self.seq,
            "its header is of {} of log {}",
            operation.seq(),
            operation.log()
        );
        Ok(operation)
    }
}

#[derive(Deserialize)]
struct SyncAnswer {
    differing: BTreeMap<AuthorLog, Option<SeqNum>>,
    operations: Vec<StoredOperation>,
}

impl Supabase {
    pub fn new(url: &str, key: &str) -> Self {
        Supabase {
            url: url.trim_end_matches('/').to_string(),
            key: key.to_string(),
            http: reqwest::Client::new(),
        }
    }

    /// The project as a node's relay, for its logs and its blobs.
    pub fn relays(&self) -> Relays {
        Relays {
            operations: Arc::new(self.clone()),
            blobs: Arc::new(self.clone()),
        }
    }

    async fn call(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, anyhow::Error> {
        let response = request.header("apikey", &self.key).send().await?;
        if response.status().is_success() {
            return Ok(response);
        }
        Err(SupabaseError::Refused {
            status: response.status(),
            answer: response.text().await.unwrap_or_default(),
        }
        .into())
    }

    async fn rpc(
        &self,
        function: &str,
        arguments: serde_json::Value,
    ) -> Result<reqwest::Response, anyhow::Error> {
        self.call(
            self.http
                .post(format!("{}/rest/v1/rpc/{function}", self.url))
                .json(&arguments),
        )
        .await
    }

    fn public_blob_url(&self, blob: &BlobHash) -> String {
        format!("{}/storage/v1/object/public/{BUCKET}/{blob}", self.url)
    }

    /// The blob's object, or `None` if the bucket doesn't have it: Storage
    /// answers a missing object with 400 or 404.
    async fn blob_object(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<Option<reqwest::Response>, anyhow::Error> {
        let response = request.send().await?;
        if matches!(
            response.status(),
            StatusCode::NOT_FOUND | StatusCode::BAD_REQUEST
        ) {
            return Ok(None);
        }
        Ok(Some(response.error_for_status()?))
    }
}

#[async_trait::async_trait]
impl OperationRelay for Supabase {
    async fn sync(
        &self,
        ours: &BTreeMap<Topic, Heights>,
    ) -> Result<BTreeMap<Topic, Synced>, anyhow::Error> {
        let answers: BTreeMap<Topic, SyncAnswer> = self
            .rpc("sync_operations", json!({ "ours": ours }))
            .await?
            .json()
            .await?;
        Ok(answers
            .into_iter()
            .map(|(topic, answer)| {
                // One row that is no operation must not keep the rest from
                // arriving; every device checks what does arrive.
                let operations = answer
                    .operations
                    .iter()
                    .filter_map(|stored| match stored.operation_of_its_place() {
                        Ok(operation) => Some(operation),
                        Err(error) => {
                            log::warn!(
                                "Left out what the relay holds at {} of log {} of topic {topic}: {error}",
                                stored.seq,
                                stored.log
                            );
                            None
                        }
                    })
                    .collect();
                let synced = Synced {
                    differing: answer.differing,
                    operations,
                };
                (topic, synced)
            })
            .collect())
    }

    async fn store(
        &self,
        operations: BTreeMap<Topic, Vec<RelayedOperation>>,
    ) -> Result<(), anyhow::Error> {
        let operations: BTreeMap<Topic, Vec<StoredOperation>> = operations
            .iter()
            .map(|(topic, operations)| (*topic, operations.iter().map(Into::into).collect()))
            .collect();
        self.rpc("store_operations", json!({ "operations": operations }))
            .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl BlobRelay for Supabase {
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error> {
        let request = self
            .http
            .get(self.public_blob_url(blob))
            .header(header::RANGE, "bytes=0-7");
        let Some(response) = self.blob_object(request).await? else {
            return Ok(None);
        };
        let front = response.bytes().await?;
        Ok(Some(size_at_front(&front).ok_or(SupabaseError::NoSize)?))
    }

    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<Got, anyhow::Error> {
        let Some(mut response) = self
            .blob_object(self.http.get(self.public_blob_url(blob)))
            .await?
        else {
            return Ok(Got::Missing);
        };
        let mut encoded = Vec::new();
        let mut longest = None;
        while let Some(chunk) = response.chunk().await? {
            encoded.extend_from_slice(&chunk);
            if longest.is_none()
                && let Some(size) = size_at_front(&encoded)
            {
                // Dropping the response leaves the rest where it is.
                if size > max_size {
                    return Ok(Got::TooLarge(size));
                }
                longest = Some(encoded_length(size));
            }
            if longest.is_some_and(|longest| encoded.len() as u64 > longest) {
                return Err(SupabaseError::LongerThanItsSize.into());
            }
        }
        if longest.is_none() {
            return Err(SupabaseError::NoSize.into());
        }
        Ok(Got::Encoded(encoded.into()))
    }

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error> {
        let uploaded = self
            .call(
                self.http
                    .post(format!("{}/storage/v1/object/{BUCKET}/{blob}", self.url))
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .body(encoded),
            )
            .await;
        match uploaded {
            Ok(_) => Ok(()),
            // Storage answers a name taken with 400, and says 409 inside.
            Err(error)
                if matches!(
                    error.downcast_ref::<SupabaseError>(),
                    Some(SupabaseError::Refused { answer, .. }) if answer.contains("\"409\"")
                ) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}

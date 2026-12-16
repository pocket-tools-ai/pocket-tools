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

// The store-operations function verifies about 1000 operations in 170 ms of
// the 2 s of CPU an Edge Function gets, besides decoding and handing them on.
const OPERATIONS_PER_REQUEST: usize = 1000;

#[derive(thiserror::Error, Debug)]
pub enum SupabaseError {
    #[error("the request to supabase failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("supabase answered {status}: {answer}")]
    Refused { status: StatusCode, answer: String },
    #[error("the relay refused operations: {0:?}")]
    OperationsRefused(Vec<RefusedOperation>),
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

// Where an operation goes is read from its header, by the relay as it
// stores it and by the device as it takes it in.
#[derive(Serialize, Deserialize)]
struct SignedOperation {
    header: Base64,
    body: Option<Base64>,
}

impl From<&RelayedOperation> for SignedOperation {
    fn from(operation: &RelayedOperation) -> Self {
        SignedOperation {
            header: Base64(operation.header_bytes()),
            body: operation.body_bytes().map(Base64),
        }
    }
}

impl TryFrom<&SignedOperation> for RelayedOperation {
    type Error = anyhow::Error;

    fn try_from(signed: &SignedOperation) -> Result<Self, Self::Error> {
        let body = signed.body.as_ref().map(|body| body.0.as_slice());
        RelayedOperation::from_bytes(&signed.header.0, body)
    }
}

#[derive(Deserialize)]
struct SyncAnswer {
    differing: BTreeMap<AuthorLog, Option<SeqNum>>,
    operations: Vec<SignedOperation>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RefusedOperation {
    pub topic: Topic,
    pub refusal: Refusal,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "reason", rename_all = "kebab-case")]
pub enum Refusal {
    /// Not a header, or not signed by the key inside it.
    NotSigned,
    NoLog,
    NotItsBody,
    NotNext {
        log: AuthorLog,
        seq: SeqNum,
        next: SeqNum,
    },
}

#[derive(Deserialize)]
struct StoreRefusal {
    refused: Vec<RefusedOperation>,
}

// The function keeps a log free of gaps, so a log split over two requests
// goes in order: the operations of each topic are in log order already.
fn in_requests(
    operations: &BTreeMap<Topic, Vec<RelayedOperation>>,
) -> Vec<BTreeMap<Topic, Vec<SignedOperation>>> {
    let mut requests: Vec<BTreeMap<Topic, Vec<SignedOperation>>> = Vec::new();
    let mut in_last = OPERATIONS_PER_REQUEST;
    for (topic, of_topic) in operations {
        for operation in of_topic {
            if in_last == OPERATIONS_PER_REQUEST {
                requests.push(BTreeMap::new());
                in_last = 0;
            }
            let last = requests.last_mut().expect("pushed above");
            last.entry(*topic).or_default().push(operation.into());
            in_last += 1;
        }
    }
    requests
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

    // Every request starts as one of these two: storing and the functions
    // ask for the project's key, reading the public bucket asks for none.
    fn post_with_key(&self, path: &str) -> reqwest::RequestBuilder {
        self.http
            .post(format!("{}/{path}", self.url))
            .header("apikey", &self.key)
    }

    fn get_public_blob(&self, blob: &BlobHash) -> reqwest::RequestBuilder {
        self.http.get(format!(
            "{}/storage/v1/object/public/{BUCKET}/{blob}",
            self.url
        ))
    }

    async fn rpc(
        &self,
        function: &str,
        arguments: serde_json::Value,
    ) -> Result<reqwest::Response, SupabaseError> {
        let call = self.post_with_key(&format!("rest/v1/rpc/{function}"));
        answered(call.json(&arguments)).await
    }
}

async fn answered(request: reqwest::RequestBuilder) -> Result<reqwest::Response, SupabaseError> {
    let response = request.send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let answer = response.text().await.unwrap_or_default();
    // Storage answers whatever it refuses with 400, and says inside which
    // refusal it is.
    let status = serde_json::from_str::<StorageRefusal>(&answer)
        .ok()
        .and_then(|refusal| refusal.status_code.parse().ok())
        .unwrap_or(status);
    Err(SupabaseError::Refused { status, answer })
}

#[derive(Deserialize)]
struct StorageRefusal {
    #[serde(rename = "statusCode")]
    status_code: String,
}

async fn public_blob_if_held(
    read: reqwest::RequestBuilder,
) -> Result<Option<reqwest::Response>, SupabaseError> {
    match answered(read).await {
        Ok(response) => Ok(Some(response)),
        Err(SupabaseError::Refused {
            status: StatusCode::NOT_FOUND,
            ..
        }) => Ok(None),
        Err(error) => Err(error),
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
                    .filter_map(|signed| match RelayedOperation::try_from(signed) {
                        Ok(operation) => Some(operation),
                        Err(error) => {
                            log::warn!(
                                "Left out what the relay holds that is no operation, of topic {topic}: {error}"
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
        for request in in_requests(&operations) {
            let call = self
                .post_with_key("functions/v1/store-operations")
                .json(&json!({ "operations": request }));
            match answered(call).await {
                Ok(_) => {}
                Err(SupabaseError::Refused {
                    status: StatusCode::UNPROCESSABLE_ENTITY,
                    answer,
                }) => {
                    let StoreRefusal { refused } = serde_json::from_str(&answer)?;
                    return Err(SupabaseError::OperationsRefused(refused).into());
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl BlobRelay for Supabase {
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error> {
        let read_front = self
            .get_public_blob(blob)
            .header(header::RANGE, "bytes=0-7");
        let Some(response) = public_blob_if_held(read_front).await? else {
            return Ok(None);
        };
        let front = response.bytes().await?;
        Ok(Some(size_at_front(&front).ok_or(SupabaseError::NoSize)?))
    }

    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<Got, anyhow::Error> {
        let Some(mut response) = public_blob_if_held(self.get_public_blob(blob)).await? else {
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
        let upload = self
            .post_with_key(&format!("storage/v1/object/{BUCKET}/{blob}"))
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(encoded);
        match answered(upload).await {
            Ok(_) => Ok(()),
            // The bucket lets nobody replace a blob, so there is no asking
            // Storage to keep it either way: a name taken is a refusal.
            Err(SupabaseError::Refused {
                status: StatusCode::CONFLICT,
                ..
            }) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use p2panda::{
        SigningKey,
        operation::{Extensions, Header},
    };

    use super::*;

    fn log_of(author: &SigningKey, topic: Topic, count: SeqNum) -> Vec<RelayedOperation> {
        let mut log: Vec<RelayedOperation> = Vec::new();
        for seq in 0..count {
            let mut builder = Header::builder();
            if let Some(before) = log.last() {
                builder = builder.chain(seq, before.header.hash());
            }
            let header = builder.build(author, Extensions::from_topic(topic));
            log.push(RelayedOperation { header, body: None });
        }
        log
    }

    #[test]
    fn a_long_push_goes_in_requests_the_function_has_time_for_in_log_order() {
        let marta = SigningKey::generate();
        let (one, other) = (Topic::random(), Topic::random());
        // Topics go in the order of the map.
        let (first, second) = (one.min(other), one.max(other));
        let operations = BTreeMap::from([
            (first, log_of(&marta, first, 1500)),
            (second, log_of(&marta, second, 700)),
        ]);

        let requests = in_requests(&operations);

        let sizes: Vec<Vec<(Topic, usize)>> = requests
            .iter()
            .map(|request| {
                request
                    .iter()
                    .map(|(topic, of_topic)| (*topic, of_topic.len()))
                    .collect()
            })
            .collect();
        assert_eq!(
            sizes,
            [
                vec![(first, 1000)],
                vec![(first, 500), (second, 500)],
                vec![(second, 200)]
            ]
        );
        let sent: Vec<SeqNum> = requests
            .iter()
            .filter_map(|request| request.get(&first))
            .flatten()
            .map(|signed| RelayedOperation::try_from(signed).unwrap().seq())
            .collect();
        assert_eq!(sent, (0..1500).collect::<Vec<_>>());
    }
}

//! The Supabase project the app keeps its relay in: every topic's logs in a
//! table, read through the functions in `supabase/migrations` and stored
//! through the store-operations Edge Function, and blobs in a public bucket,
//! each named by its hash, kept in the encoding the node hands over and
//! stored through the store-blob Edge Function, which checks it against the
//! name. The device stores signed in with its p2panda key (`sign_in`), and
//! registers there what the relay pushes it for
//! (`Supabase::register_push_token`, `Supabase::set_push_subscriptions`).

mod sign_in;

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use base64::{Engine, display::Base64Display, engine::general_purpose::STANDARD as BASE64};
use bytes::Bytes;
use p2panda::{
    Credentials, Topic,
    operation::{Header, Operation},
};
use p2panda_core::Body;
use reqwest::StatusCode;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;
use tool::{BlobHash, NetworkId, TopicId};
use tool_relay::{
    BlobRelay, ChangeNumber, Changes, OperationRelay, RefusedLog, RelayBlob, Relays, Wanted,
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
    #[error("the relay refused the blob: {0:?}")]
    BlobRefused(BlobRefusal),
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BlobRefusal {
    NoSize,
    NotItsHash,
    LongerThanItsSize,
}

/// One Supabase project, reached with its publishable key by this device,
/// which signs in with its key to store and to be pushed. Cheap to clone:
/// clones share the session.
#[derive(Clone)]
pub struct Supabase {
    url: String,
    key: String,
    credentials: Credentials,
    http: reqwest::Client,
    session: Arc<sign_in::CachedSession>,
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

impl From<&Operation> for SignedOperation {
    fn from(operation: &Operation) -> Self {
        SignedOperation {
            // p2panda only encodes a header through its own codec, so that
            // it always turns back into the exact bytes it was signed over.
            header: Base64(operation.header.encode()),
            body: operation.body.as_ref().map(|body| Base64(body.to_bytes())),
        }
    }
}

impl SignedOperation {
    fn operation(&self) -> Result<Operation, anyhow::Error> {
        let header = Header::decode(&self.header.0)?;
        let body = self.body.as_ref().map(|body| Body::from_bytes(&body.0));
        Ok(Operation::from_parts(header, body))
    }
}

#[derive(Deserialize)]
struct StoreAnswer {
    refused: Vec<RefusedLog>,
}

#[derive(Deserialize)]
struct BlobRefused {
    refusal: BlobRefusal,
}

// The function keeps a log free of gaps, so a log split over two requests
// goes in order: the operations of each topic are in log order already.
fn in_requests(
    operations: &BTreeMap<Topic, Vec<Operation>>,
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
    pub fn new(url: &str, key: &str, credentials: Credentials) -> Self {
        Supabase {
            url: url.trim_end_matches('/').to_string(),
            key: key.to_string(),
            credentials,
            http: reqwest::Client::new(),
            session: Arc::default(),
        }
    }

    /// The access token of the device's session: what calls to the
    /// project's functions carry as their bearer.
    pub async fn access_token(&self) -> Result<String, SupabaseError> {
        self.session
            .access_token(&self.http, &self.url, &self.key, &self.credentials)
            .await
    }

    /// Sends `request` to `path` as the signed-in device. A session Auth
    /// turns down is signed in for again, once.
    async fn send_as_signed_in_device(
        &self,
        method: reqwest::Method,
        path: &str,
        request: impl Fn(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, SupabaseError> {
        let mut retried = false;
        loop {
            let token = self.access_token().await?;
            let call = self
                .http
                .request(method.clone(), format!("{}/{path}", self.url))
                .header("apikey", &self.key)
                .bearer_auth(&token);
            match send_and_refuse_errors(request(call)).await {
                Err(SupabaseError::Refused {
                    status: StatusCode::UNAUTHORIZED,
                    ..
                }) if !retried => {
                    self.session.forget_session_with_token(&token).await;
                    retried = true;
                }
                answer => return answer,
            }
        }
    }

    /// Has the relay push this device's FCM token for the topics it
    /// follows: the one token of its key, replacing any before.
    pub async fn register_push_token(&self, fcm_token: &str) -> Result<(), SupabaseError> {
        let row = json!({
            "public_key": self.credentials.verifying_key().to_hex(),
            "fcm_token": fcm_token,
        });
        self.send_as_signed_in_device(reqwest::Method::POST, "rest/v1/push_tokens", |call| {
            call.header("Prefer", "resolution=merge-duplicates,return=minimal")
                .json(&row)
        })
        .await?;
        Ok(())
    }

    /// Stops the relay pushing to this device: with notifications off, it
    /// keeps no token for it.
    pub async fn unregister_push_token(&self) -> Result<(), SupabaseError> {
        let key = self.credentials.verifying_key().to_hex();
        let path = format!("rest/v1/push_tokens?public_key=eq.{key}");
        self.send_as_signed_in_device(reqwest::Method::DELETE, &path, |call| call)
            .await?;
        Ok(())
    }

    /// The topics this device wants pushes for, in each tool's network, now:
    /// whatever it followed before and is not among them is dropped, in
    /// networks it no longer names too.
    pub async fn set_push_subscriptions(
        &self,
        followed: &HashMap<NetworkId, Vec<TopicId>>,
    ) -> Result<(), SupabaseError> {
        let followed: HashMap<String, Vec<String>> = followed
            .iter()
            .map(|(network, topics)| {
                let topics = topics.iter().map(TopicId::to_string).collect();
                (network.to_string(), topics)
            })
            .collect();
        let arguments = json!({ "followed": followed });
        self.send_as_signed_in_device(
            reqwest::Method::POST,
            "rest/v1/rpc/set_push_subscriptions",
            |call| call.json(&arguments),
        )
        .await?;
        Ok(())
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

    async fn rpc<T: for<'de> Deserialize<'de>>(
        &self,
        function: &str,
        arguments: serde_json::Value,
    ) -> Result<T, SupabaseError> {
        let call = self.post_with_key(&format!("rest/v1/rpc/{function}"));
        Ok(send_and_refuse_errors(call.json(&arguments))
            .await?
            .json()
            .await?)
    }
}

async fn send_and_refuse_errors(
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, SupabaseError> {
    refuse_error_response(request.send().await?).await
}

/// The response, if it is a success; what it refused, if not.
async fn refuse_error_response(
    response: reqwest::Response,
) -> Result<reqwest::Response, SupabaseError> {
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
    match send_and_refuse_errors(read).await {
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
    async fn changes(
        &self,
        since: &BTreeMap<Topic, ChangeNumber>,
    ) -> Result<BTreeMap<Topic, Changes>, anyhow::Error> {
        Ok(self.rpc("changed_logs", json!({ "since": since })).await?)
    }

    async fn operations(
        &self,
        wanted: &Wanted,
    ) -> Result<BTreeMap<Topic, Vec<Operation>>, anyhow::Error> {
        let answers: BTreeMap<Topic, Vec<SignedOperation>> = self
            .rpc("operations_above", json!({ "above": wanted }))
            .await?;
        Ok(answers
            .into_iter()
            .map(|(topic, signed)| {
                // One row that is no operation must not keep the rest from
                // arriving; every device checks what does arrive.
                let operations = signed
                    .iter()
                    .filter_map(|signed| match signed.operation() {
                        Ok(operation) => Some(operation),
                        Err(error) => {
                            log::warn!(
                                "Left out what the relay holds that is no operation, of topic {topic}: {error}"
                            );
                            None
                        }
                    })
                    .collect();
                (topic, operations)
            })
            .collect())
    }

    async fn store(
        &self,
        network: &NetworkId,
        operations: BTreeMap<Topic, Vec<Operation>>,
    ) -> Result<Vec<RefusedLog>, anyhow::Error> {
        let mut refused = Vec::new();
        for request in in_requests(&operations) {
            let body = json!({ "operations": request, "network": network.to_string() });
            let answer: StoreAnswer = self
                .send_as_signed_in_device(
                    reqwest::Method::POST,
                    "functions/v1/store-operations",
                    |call| call.json(&body),
                )
                .await?
                .json()
                .await?;
            refused.extend(answer.refused);
        }
        Ok(refused)
    }
}

#[async_trait::async_trait]
impl BlobRelay for Supabase {
    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<RelayBlob, anyhow::Error> {
        let Some(mut response) = public_blob_if_held(self.get_public_blob(blob)).await? else {
            return Ok(RelayBlob::Missing);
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
                    return Ok(RelayBlob::TooLarge(size));
                }
                longest = Some(encoded_length(size));
            }
            if longest.is_some_and(|longest| encoded.len() as u64 > longest) {
                return Err(SupabaseError::BlobRefused(BlobRefusal::LongerThanItsSize).into());
            }
        }
        if longest.is_none() {
            return Err(SupabaseError::BlobRefused(BlobRefusal::NoSize).into());
        }
        Ok(RelayBlob::Encoded(encoded.into()))
    }

    async fn has(&self, blob: &BlobHash) -> Result<bool, anyhow::Error> {
        // A HEAD of a missing blob is a bare 400; a GET says "not found"
        // inside, and its first byte is all that comes.
        let first_byte = self
            .get_public_blob(blob)
            .header(reqwest::header::RANGE, "bytes=0-0");
        Ok(public_blob_if_held(first_byte).await?.is_some())
    }

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error> {
        let upload = self
            .post_with_key(&format!("functions/v1/store-blob/{blob}"))
            .body(encoded);
        match send_and_refuse_errors(upload).await {
            Ok(_) => Ok(()),
            Err(SupabaseError::Refused {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                answer,
            }) => {
                let BlobRefused { refusal } = serde_json::from_str(&answer)?;
                Err(SupabaseError::BlobRefused(refusal).into())
            }
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use p2panda::SigningKey;
    use tool_relay::{SeqNum, seq_num_of, testing::log_of};

    use super::*;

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
            .map(|signed| seq_num_of(&signed.operation().unwrap()))
            .collect();
        assert_eq!(sent, (0..1500).collect::<Vec<_>>());
    }
}

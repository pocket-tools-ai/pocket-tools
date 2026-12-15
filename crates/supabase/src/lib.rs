//! The Supabase project the app keeps its relay in: every topic's logs in a
//! table, reached through the functions in `supabase/migrations`, and blobs in
//! a public bucket, each named by its hash and kept in the encoding the node
//! hands over and checks.

use std::{collections::BTreeMap, sync::Arc};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use bytes::Bytes;
use p2panda::Topic;
use reqwest::{StatusCode, header};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tool::BlobHash;
use tool_relay::{
    AuthorLog, BlobRelay, Heights, OperationRelay, RelayedOperation, Relays, SeqNum, Synced,
};

const BUCKET: &str = "blobs";

#[derive(thiserror::Error, Debug)]
pub enum SupabaseError {
    #[error("supabase answered {status}: {answer}")]
    Refused { status: StatusCode, answer: String },
    #[error("the blob's encoding has more than {0} bytes")]
    TooLarge(u64),
}

/// One Supabase project, reached with its publishable key. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Supabase {
    url: String,
    key: String,
    http: reqwest::Client,
}

#[derive(Serialize, Deserialize)]
struct StoredOperation {
    log: String,
    seq: SeqNum,
    header: String,
    body: Option<String>,
}

#[derive(Deserialize)]
struct SyncAnswer {
    heights: BTreeMap<String, SeqNum>,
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

fn decode(stored: StoredOperation) -> Result<RelayedOperation, anyhow::Error> {
    let header = BASE64.decode(stored.header)?;
    let body = stored.body.map(|body| BASE64.decode(body)).transpose()?;
    RelayedOperation::from_bytes(&header, body.as_deref())
}

#[async_trait::async_trait]
impl OperationRelay for Supabase {
    async fn sync(
        &self,
        ours: &BTreeMap<Topic, Heights>,
    ) -> Result<BTreeMap<Topic, Synced>, anyhow::Error> {
        let by_hex: BTreeMap<String, Topic> =
            ours.keys().map(|topic| (topic.to_hex(), *topic)).collect();
        let ours: BTreeMap<String, BTreeMap<String, SeqNum>> = ours
            .iter()
            .map(|(topic, heights)| {
                let heights = heights
                    .iter()
                    .map(|(log, height)| (log.to_string(), *height))
                    .collect();
                (topic.to_hex(), heights)
            })
            .collect();
        let answers: BTreeMap<String, SyncAnswer> = self
            .rpc("sync_operations", json!({ "ours": ours }))
            .await?
            .json()
            .await?;
        let mut synced = BTreeMap::new();
        for (topic, answer) in answers {
            let Some(topic) = by_hex.get(&topic) else {
                continue;
            };
            let mut heights = Heights::new();
            for (log, height) in answer.heights {
                heights.insert(log.parse::<AuthorLog>()?, height);
            }
            // Anyone may store anything: what does not even decode is left
            // out, and every device checks the rest.
            let operations = answer
                .operations
                .into_iter()
                .filter_map(|stored| decode(stored).ok())
                .collect();
            synced.insert(
                *topic,
                Synced {
                    heights,
                    operations,
                },
            );
        }
        Ok(synced)
    }

    async fn store(
        &self,
        operations: BTreeMap<Topic, Vec<RelayedOperation>>,
    ) -> Result<(), anyhow::Error> {
        let operations: BTreeMap<String, Vec<StoredOperation>> = operations
            .iter()
            .map(|(topic, operations)| {
                let operations = operations
                    .iter()
                    .map(|operation| StoredOperation {
                        log: operation.log().to_string(),
                        seq: operation.seq(),
                        header: BASE64.encode(operation.header_bytes()),
                        body: operation.body_bytes().map(|body| BASE64.encode(body)),
                    })
                    .collect();
                (topic.to_hex(), operations)
            })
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
        let size = front
            .first_chunk::<8>()
            .ok_or_else(|| anyhow::anyhow!("its encoding has no size"))?;
        Ok(Some(u64::from_le_bytes(*size)))
    }

    async fn get(&self, blob: &BlobHash, max_encoded: u64) -> Result<Option<Bytes>, anyhow::Error> {
        let Some(mut response) = self
            .blob_object(self.http.get(self.public_blob_url(blob)))
            .await?
        else {
            return Ok(None);
        };
        if response
            .content_length()
            .is_some_and(|length| length > max_encoded)
        {
            return Err(SupabaseError::TooLarge(max_encoded).into());
        }
        let mut encoded = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if (encoded.len() + chunk.len()) as u64 > max_encoded {
                return Err(SupabaseError::TooLarge(max_encoded).into());
            }
            encoded.extend_from_slice(&chunk);
        }
        Ok(Some(encoded.into()))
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

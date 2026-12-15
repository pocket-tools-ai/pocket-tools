//! A blob for a private topic is encrypted to the topic's space as it is
//! stored, as Dash Chat does with media: its hash is the ciphertext's, so
//! only members can read it, and the relay and everyone else in the network
//! only ever hold ciphertext. What decrypts it travels at its front: the id
//! of the space's secret it was encrypted with, and the nonce.

use std::time::Duration;

use p2panda::spaces::Space;
use tool::{BlobHash, TopicId};

use super::{MAX_BLOB_BYTES, ShownBlob, ToolBlobs, blob_hash};
use crate::{Envelope, StoreError, ToolNodeError, spaces::OpenSpace};
use tool_store::StoredBlob;

/// Keeps blobs apart from the space's own messages, which share its secrets.
const BLOB_AUX_INFO: &[u8] = b"einesdebutxaca/blob/v1";
const SECRET_ID_LEN: usize = 32;
const NONCE_LEN: usize = 24;
/// How long a space that was only just made or joined may take to have a
/// secret to encrypt with.
const SECRET_WAIT: Duration = Duration::from_secs(10);
const AUTHENTICATION_TAG_LEN: usize = 16;

async fn encrypt(space: &Space<Envelope>, plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let deadline = tokio::time::Instant::now() + SECRET_WAIT;
    loop {
        let encrypted = space
            .with_secrets(|secrets| secrets.encrypt_aux(BLOB_AUX_INFO, plaintext))
            .await
            .map_err(|error| error.to_string())?;
        match encrypted {
            Ok((secret, nonce, ciphertext)) => {
                let grown_by = SECRET_ID_LEN + NONCE_LEN + AUTHENTICATION_TAG_LEN;
                let mut blob = Vec::with_capacity(grown_by + plaintext.len());
                blob.extend_from_slice(&secret);
                blob.extend_from_slice(&nonce);
                blob.extend_from_slice(&ciphertext);
                return Ok(blob);
            }
            Err(error) if tokio::time::Instant::now() >= deadline => {
                return Err(error.to_string());
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(250)).await,
        }
    }
}

async fn decrypt(space: &Space<Envelope>, blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < SECRET_ID_LEN + NONCE_LEN {
        return Err("it is not an encrypted blob".to_string());
    }
    let (secret, rest) = blob.split_at(SECRET_ID_LEN);
    let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
    let secret: [u8; SECRET_ID_LEN] = secret.try_into().expect("split at its length");
    let nonce: [u8; NONCE_LEN] = nonce.try_into().expect("split at its length");
    space
        .with_secrets(|secrets| secrets.decrypt_aux(secret, BLOB_AUX_INFO, nonce, ciphertext))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

fn failed(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Blobs(error.to_string())
}

impl ToolBlobs {
    /// The private topic's space, if `topic` is one: what is stored for an
    /// operation in a topic in the open stays as it is.
    async fn space_of(
        &self,
        topic: Option<TopicId>,
    ) -> Result<Option<std::sync::Arc<OpenSpace<Envelope>>>, ToolNodeError> {
        let Some(topic) = topic else {
            return Ok(None);
        };
        if let Some(open) = self.open_spaces.get(&topic).await {
            return Ok(Some(open));
        }
        match self.sync.store.operations.topic_type(&topic)? {
            Some(_) => Ok(None),
            None => Err(StoreError::UnknownTopic(topic.to_string()).into()),
        }
    }

    /// Keeps bytes the tool stored, `mime` saying what they are; gives the
    /// hash an operation names them by. `topic` is the topic of that
    /// operation, which a private one needs: the bytes are encrypted to its
    /// space before they are kept, so the hash is the ciphertext's. They are
    /// kept until the node closes, and for good once an operation names
    /// them.
    pub async fn store(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<TopicId>,
    ) -> Result<BlobHash, ToolNodeError> {
        let space = self.space_of(topic).await?;
        let bytes = match &space {
            Some(open) => encrypt(&*open.space.joined().await?, &bytes)
                .await
                .map_err(failed)?,
            None => bytes,
        };
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return Err(failed(format!("a blob may weigh {MAX_BLOB_BYTES} bytes")));
        }
        let kept = self.sync.blobs.put(bytes).await.map_err(failed)?;
        let hash = blob_hash(kept.hash());
        self.keep_until_closed(kept);
        let stored = StoredBlob {
            mime: mime.to_string(),
            private_topic: space.map(|open| open.space.topic),
        };
        self.sync.store.stored_blobs.remember(&hash, &stored)?;
        Ok(hash)
    }

    /// A blob the tool shows: one it stored, or one an operation names,
    /// once it is on this device. Decrypted, if it is of a private topic
    /// this device is in.
    pub async fn read(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(bytes) = self.sync.blobs.read(hash).await else {
            return Ok(None);
        };
        let store = &self.sync.store;
        let stored = store.stored_blobs.get(hash)?;
        let private_topic = match &stored {
            Some(stored) => stored.private_topic,
            // It arrived from someone else: the operation that names it
            // says where it belongs.
            None => store.operations.topic_naming_blob(hash)?,
        };
        let bytes = match self.space_of(private_topic).await {
            Ok(Some(open)) => decrypt(&*open.space.joined().await?, &bytes)
                .await
                .map_err(failed)?,
            _ => bytes,
        };
        Ok(Some(ShownBlob {
            bytes,
            mime: stored.map(|stored| stored.mime),
        }))
    }
}

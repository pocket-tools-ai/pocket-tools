//! A blob named in a private topic is encrypted to the topic's space before
//! it is stored, as Dash Chat does with media: its hash is the ciphertext's,
//! so only members can read it, and the relay and everyone else in the
//! network only ever hold ciphertext. What decrypts it travels at its front:
//! the id of the space's secret it was encrypted with, and the nonce.

use std::time::Duration;

use p2panda::spaces::Space;
use tool::BlobHash;

use super::PrivateSpace;
use crate::{Envelope, ToolNode, ToolNodeError};

/// Keeps blobs apart from the space's own messages, which share its secrets.
const BLOB_AUX_INFO: &[u8] = b"einesdebutxaca/blob/v1";
const SECRET_ID_LEN: usize = 32;
const NONCE_LEN: usize = 24;
/// How long a space that was only just made or joined may take to have a
/// secret to encrypt with.
const SECRET_WAIT: Duration = Duration::from_secs(10);

/// What a blob grows by when it is encrypted.
pub(crate) const ENCRYPTION_OVERHEAD: usize = SECRET_ID_LEN + NONCE_LEN + 16;

pub(crate) async fn encrypt(space: &Space<Envelope>, plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let deadline = tokio::time::Instant::now() + SECRET_WAIT;
    loop {
        let encrypted = space
            .with_secrets(|secrets| secrets.encrypt_aux(BLOB_AUX_INFO, plaintext))
            .await
            .map_err(|error| error.to_string())?;
        match encrypted {
            Ok((secret, nonce, ciphertext)) => {
                let mut blob = Vec::with_capacity(ENCRYPTION_OVERHEAD + plaintext.len());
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

pub(crate) async fn decrypt(space: &Space<Envelope>, blob: &[u8]) -> Result<Vec<u8>, String> {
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

impl ToolNode {
    /// The blobs, encrypted to the private topic's space: what an operation
    /// there names. Each keeps the type the tool said the bytes are.
    pub(crate) async fn encrypted(
        &self,
        space: &PrivateSpace<Envelope>,
        blobs: Vec<BlobHash>,
    ) -> Result<Vec<BlobHash>, ToolNodeError> {
        let mut encrypted = Vec::with_capacity(blobs.len());
        for blob in blobs {
            let plaintext = self
                .blobs()
                .read(blob)
                .await
                .ok_or_else(|| failed(format!("the blob {blob} is not on this device")))?;
            let ciphertext = encrypt(&*space.joined().await?, &plaintext)
                .await
                .map_err(failed)?;
            let hash = self
                .blob_sync
                .keep_unnamed(ciphertext)
                .await
                .map_err(failed)?;
            if let Some(mime) = self.store().operations.blob_type(&blob)? {
                self.store().operations.set_blob_type(&hash, &mime)?;
            }
            encrypted.push(hash);
        }
        Ok(encrypted)
    }

    /// The blob as the tool reads it: decrypted, if an operation in a
    /// private topic names it.
    pub(crate) async fn readable(
        &self,
        blob: &BlobHash,
        bytes: Vec<u8>,
    ) -> Result<Vec<u8>, ToolNodeError> {
        let Some(topic) = self.store().operations.topic_naming_blob(blob)? else {
            return Ok(bytes);
        };
        let Some(open) = self.spaces.get(&topic).await else {
            return Ok(bytes);
        };
        decrypt(&*open.space.joined().await?, &bytes)
            .await
            .map_err(failed)
    }
}

//! A blob's hash is its ciphertext's, so the relay and everyone else in the
//! network only ever hold ciphertext. The id of the secret that decrypts it and
//! the nonce travel at its front.

use std::time::Duration;

use super::Membership;
use crate::ToolNodeError;

/// Keeps blobs apart from the space's own messages, which share its secrets.
const BLOB_AUX_INFO: &[u8] = b"einesdebutxaca/blob/v1";
const SECRET_ID_LEN: usize = 32;
const NONCE_LEN: usize = 24;
/// A space only just made or joined may not have a secret to encrypt with yet.
const SECRET_WAIT: Duration = Duration::from_secs(10);
const AUTHENTICATION_TAG_LEN: usize = 16;

fn failed(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::blobs(error.to_string())
}

impl Membership {
    pub(crate) async fn encrypt_blob(&self, plaintext: &[u8]) -> Result<Vec<u8>, ToolNodeError> {
        let space = self.wait_until_joined().await?;
        let deadline = tokio::time::Instant::now() + SECRET_WAIT;
        loop {
            let encrypted = space
                .with_secrets(|secrets| secrets.encrypt_aux(BLOB_AUX_INFO, plaintext))
                .await
                .map_err(failed)?;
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
                    return Err(failed(error));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(250)).await,
            }
        }
    }

    pub(crate) async fn decrypt_blob(&self, blob: &[u8]) -> Result<Vec<u8>, ToolNodeError> {
        let space = self.wait_until_joined().await?;
        if blob.len() < SECRET_ID_LEN + NONCE_LEN {
            return Err(ToolNodeError::NotAnEncryptedBlob);
        }
        let (secret, rest) = blob.split_at(SECRET_ID_LEN);
        let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
        let secret: [u8; SECRET_ID_LEN] = secret.try_into().expect("split at its length");
        let nonce: [u8; NONCE_LEN] = nonce.try_into().expect("split at its length");
        space
            .with_secrets(|secrets| secrets.decrypt_aux(secret, BLOB_AUX_INFO, nonce, ciphertext))
            .await
            .map_err(failed)?
            .map_err(failed)
    }
}

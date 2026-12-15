//! What this node serves: only the blobs its tool's operations name, and
//! what their bundles hold.

use iroh_blobs::{
    Hash,
    provider::events::{AbortReason, ProviderMessage},
};

use super::{blob_hash, sync::BlobSync};

impl BlobSync {
    async fn servable(&self, hash: Hash) -> bool {
        if self.state().in_bundles.contains(&hash) {
            return true;
        }
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.names_blob(&blob_hash(hash)).unwrap_or(false))
            .await
            .unwrap_or(false)
    }

    async fn verdict(&self, hash: Hash) -> Result<(), AbortReason> {
        if self.servable(hash).await {
            Ok(())
        } else {
            Err(AbortReason::Permission)
        }
    }

    pub(super) async fn serve(self, mut requests: tokio::sync::mpsc::Receiver<ProviderMessage>) {
        while let Some(request) = requests.recv().await {
            match request {
                ProviderMessage::GetRequestReceived(asked) => {
                    let verdict = self.verdict(asked.inner.request.hash).await;
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::GetManyRequestReceived(asked) => {
                    let mut verdict = Ok(());
                    for hash in asked.inner.request.hashes.iter() {
                        if self.verdict(*hash).await.is_err() {
                            verdict = Err(AbortReason::Permission);
                        }
                    }
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::ObserveRequestReceived(asked) => {
                    let verdict = self.verdict(asked.inner.request.hash).await;
                    asked.tx.send(verdict).await.ok();
                }
                // Nobody writes into this device's store.
                ProviderMessage::PushRequestReceived(asked) => {
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                }
                _ => {}
            }
        }
    }
}

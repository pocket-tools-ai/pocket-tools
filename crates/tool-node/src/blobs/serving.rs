//! What this node serves to whoever is in the tool's network: a blob if and
//! only if the tool needs it here.

use iroh_blobs::{
    Hash,
    provider::events::{AbortReason, ProviderMessage},
};

use super::{needed::needed, sync::BlobSync};

impl BlobSync {
    async fn verdict(&self, asked: impl IntoIterator<Item = Hash>) -> Result<(), AbortReason> {
        let needed = needed(&self.store, &self.blobs, &self.me)
            .await
            .map_err(|_| AbortReason::Permission)?;
        if asked.into_iter().all(|hash| needed.contains_key(&hash)) {
            Ok(())
        } else {
            Err(AbortReason::Permission)
        }
    }

    pub(super) async fn serve(self, mut requests: tokio::sync::mpsc::Receiver<ProviderMessage>) {
        while let Some(request) = requests.recv().await {
            match request {
                ProviderMessage::GetRequestReceived(asked) => {
                    let request = &asked.inner.request;
                    // Asked as a list, a blob would bring along whatever it
                    // names, needed or not.
                    let verdict = if request.ranges.is_blob() {
                        self.verdict([request.hash]).await
                    } else {
                        Err(AbortReason::Permission)
                    };
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::GetManyRequestReceived(asked) => {
                    let hashes = asked.inner.request.hashes.iter().copied();
                    let verdict = self.verdict(hashes).await;
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::ObserveRequestReceived(asked) => {
                    let verdict = self.verdict([asked.inner.request.hash]).await;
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

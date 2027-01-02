use iroh_blobs::{
    Hash,
    provider::events::{AbortReason, ProviderMessage},
};

use super::{blob_hash, sync::BlobSync};
use crate::ToolNodeError;

impl BlobSync {
    /// Every request asks this, so it does not work out all the tool needs, as
    /// `needed` does.
    async fn needs(&self, hash: Hash) -> Result<bool, ToolNodeError> {
        if self.store.topic_naming_blob(&blob_hash(hash))?.is_some() {
            return Ok(true);
        }
        let avatars = self.store.versions.list_needed_avatars(&self.me)?;
        if avatars.iter().any(|(avatar, _)| *avatar == blob_hash(hash)) {
            return Ok(true);
        }
        for wanted in self.store.versions.list_needed_bundles(&self.me)? {
            if self.blobs.bundle_blobs(wanted.bundle).await.contains(&hash) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn check_all_needed(
        &self,
        asked: impl IntoIterator<Item = Hash>,
    ) -> Result<(), AbortReason> {
        for hash in asked {
            if !self
                .needs(hash)
                .await
                .map_err(|_| AbortReason::Permission)?
            {
                return Err(AbortReason::Permission);
            }
        }
        Ok(())
    }

    pub(super) async fn serve(self, mut requests: tokio::sync::mpsc::Receiver<ProviderMessage>) {
        while let Some(request) = requests.recv().await {
            match request {
                ProviderMessage::GetRequestReceived(asked) => {
                    let request = &asked.inner.request;
                    // Asked as a list, a blob would bring along whatever it names,
                    // needed or not.
                    let verdict = if request.ranges.is_blob() {
                        self.check_all_needed([request.hash]).await
                    } else {
                        Err(AbortReason::Permission)
                    };
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::GetManyRequestReceived(asked) => {
                    let hashes = asked.inner.request.hashes.iter().copied();
                    let verdict = self.check_all_needed(hashes).await;
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::ObserveRequestReceived(asked) => {
                    let verdict = self.check_all_needed([asked.inner.request.hash]).await;
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::PushRequestReceived(asked) => {
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                }
                _ => {}
            }
        }
    }
}

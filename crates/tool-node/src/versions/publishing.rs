use tool::{BundleHash, RulesHash};

use super::{VersionsTopic, take_in};
use crate::{ToolNodeError, VersionOp};

impl VersionsTopic {
    /// Publishes a version of the tool, as its author: this bundle, whose
    /// rules files have this hash, taking in the change request `accepts`
    /// if it does. The bundle must be on this device: the version names it,
    /// and it travels with it. Resolves with the hash of the operation that
    /// says so.
    pub async fn publish_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        accepts: Option<&str>,
    ) -> Result<String, ToolNodeError> {
        self.has_bundle(bundle).await?;
        self.publish(VersionOp::Version {
            bundle,
            rules,
            accepts: accepts.map(str::to_string),
        })
        .await
    }

    /// Asks the tool's author for a change: the whole edited bundle, whose
    /// rules files have this hash, made on the version `based_on`. The bundle
    /// must be on this device, and travels with the request. Resolves with
    /// the request's hash.
    pub async fn request_change(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        based_on: &str,
    ) -> Result<String, ToolNodeError> {
        self.has_bundle(bundle).await?;
        self.publish(VersionOp::ChangeRequest {
            bundle,
            rules,
            based_on: based_on.to_string(),
        })
        .await
    }

    /// Turns down a change request, as the tool's author. Resolves with the
    /// decline's hash.
    pub async fn decline_change_request(&self, request: &str) -> Result<String, ToolNodeError> {
        self.publish(VersionOp::Decline {
            declines: request.to_string(),
        })
        .await
    }

    /// Publishes the operation and takes it in before returning, so whoever
    /// reads right after sees it.
    async fn publish(&self, version_op: VersionOp) -> Result<String, ToolNodeError> {
        self.store.versions.validate_draft(&self.me, &version_op)?;
        let header = {
            let _one_at_a_time = self.topic.publishing.lock().await;
            let header = self.topic.publish(version_op.clone()).await?;
            take_in(&self.store, &self.blobs, &header, &version_op)?;
            header
        };
        let hash = header.hash().to_hex();
        self.blobs
            .keep_named(&hash, true, &version_op.blobs())
            .await;
        self.relay.nudge();
        Ok(hash)
    }

    /// Refused unless the whole bundle is on this device.
    async fn has_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::Blobs(format!(
                "the bundle {bundle} is not on this device"
            ))),
            Err(error) => Err(ToolNodeError::Blobs(error.to_string())),
        }
    }
}

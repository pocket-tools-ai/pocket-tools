use tool::{BundleHash, OpHash, RulesHash};
use tool_store::VersionOp;

use super::VersionsTopic;
use crate::{ToolNodeError, take_in::publish_and_take_in};

impl VersionsTopic {
    /// Publishes a version of the tool, as its author: called `name`, this
    /// bundle, whose rules have this hash, taking in the change request
    /// `accepts` if it does. The bundle must be on this device: the version
    /// names it, and it travels with it. Resolves with the hash of the
    /// operation that says so.
    pub async fn publish_version(
        &self,
        name: String,
        bundle: BundleHash,
        rules: RulesHash,
        accepts: Option<OpHash>,
    ) -> Result<OpHash, ToolNodeError> {
        self.has_bundle(bundle).await?;
        self.publish(VersionOp::Version {
            name,
            bundle,
            rules,
            accepts,
        })
        .await
    }

    /// Asks the tool's author for a change: the tool called `name`, and the
    /// whole edited bundle, whose rules have this hash, made on the version
    /// `based_on`. The bundle must be on this device, and travels with the
    /// request. Resolves with the request's hash.
    pub async fn request_change(
        &self,
        name: String,
        bundle: BundleHash,
        rules: RulesHash,
        based_on: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.has_bundle(bundle).await?;
        self.publish(VersionOp::ChangeRequest {
            name,
            bundle,
            rules,
            based_on,
        })
        .await
    }

    /// Turns down a change request, as the tool's author. Resolves with the
    /// decline's hash.
    pub async fn decline_change_request(&self, request: OpHash) -> Result<OpHash, ToolNodeError> {
        self.publish(VersionOp::Decline { declines: request }).await
    }

    async fn publish(&self, version_op: VersionOp) -> Result<OpHash, ToolNodeError> {
        self.store.versions.validate_draft(&self.me, &version_op)?;
        let publishing = self.topic.publish(version_op.clone());
        publish_and_take_in(
            &self.store,
            &self.store.tool().versions_topic_id(),
            &version_op,
            super::take_in_version,
            publishing,
        )
        .await
    }

    /// Refused unless the whole bundle is on this device.
    async fn has_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::BundleNotHere(bundle)),
            Err(error) => Err(ToolNodeError::blobs(error)),
        }
    }
}

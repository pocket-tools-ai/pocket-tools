use tool::{BundleHash, RulesHash};

use crate::{Envelope, ToolNode, ToolNodeError, VersionOp};

impl ToolNode {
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
        self.publish_version_op(VersionOp::Version {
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
    pub async fn publish_change_request(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        based_on: &str,
    ) -> Result<String, ToolNodeError> {
        self.has_bundle(bundle).await?;
        self.publish_version_op(VersionOp::ChangeRequest {
            bundle,
            rules,
            based_on: based_on.to_string(),
        })
        .await
    }

    /// Turns down a change request, as the tool's author. Resolves with the
    /// decline's hash.
    pub async fn decline_change_request(&self, request: &str) -> Result<String, ToolNodeError> {
        self.publish_version_op(VersionOp::Decline {
            declines: request.to_string(),
        })
        .await
    }

    async fn publish_version_op(&self, version_op: VersionOp) -> Result<String, ToolNodeError> {
        self.store()
            .versions
            .validate_draft(&self.author(), &version_op)?;
        let envelope = Envelope {
            // What it answers or was made on is all it builds on.
            deps: version_op
                .refers_to()
                .map(str::to_string)
                .into_iter()
                .collect(),
            op_type: version_op.op_type().to_string(),
            payload: version_op.payload(),
            blobs: version_op.blobs(),
            rules: String::new(),
        };
        let topic = self.store().versions_topic_id();
        self.topics.publish(&topic, envelope).await
    }
}

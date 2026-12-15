use std::sync::Arc;

use p2panda::operation::Header;
use tool::{BundleHash, Op, RulesHash, TopicId, VERSIONS_TOPIC_TYPE};

use crate::{
    ToolNode, ToolNodeError, ToolStore, Topic, VersionOp, blobs::sync::BlobSync,
    open_topic::OnOperation,
};

/// The versions topic as short-lived messages know it: none of them is of
/// its type, so none is ever accepted there.
pub(crate) fn versions_topic(topic_id: TopicId) -> Topic {
    Topic {
        id: topic_id,
        topic_type: VERSIONS_TOPIC_TYPE.to_string(),
        key: String::new(),
    }
}

/// What is done with each operation of the versions topic: the store takes
/// it in and validates it, and the bundle it names may be wanted.
pub(crate) fn takes_in_versions(store: ToolStore, blob_sync: BlobSync) -> OnOperation<VersionOp> {
    Arc::new(move |header: &Header, version_op: &VersionOp| {
        let topic_id = store.versions_topic_id();
        let op = Op {
            hash: header.hash().to_hex(),
            author: header.verifying_key.to_hex(),
            timestamp: header.extensions.timestamp().into(),
            op_type: version_op.op_type().to_string(),
            payload: version_op.payload(),
            deps: Vec::new(),
            blobs: version_op.blobs(),
            rules: String::new(),
        };
        store.receive(&topic_id, u64::from(header.seq_num), &op)?;
        blob_sync.received(topic_id, &op);
        Ok(())
    })
}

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
        let named = version_op.blobs();
        let header = self.versions.publish(version_op).await?;
        let hash = header.hash().to_hex();
        self.blob_sync.keep_named(&hash, true, &named).await;
        self.nudge_relay();
        Ok(hash)
    }
}

use tool::{BundleHash, OpHash, RulesHash, VersionHash};
use tool_store::{Branch, ChangeRequest, StoreError, Version, VersionOp};

use super::VersionsTopic;
use crate::{ToolNodeError, ingest::publish_and_ingest};

impl VersionsTopic {
    /// `bundle` is not looked into: `publish_new_version` checks the files first.
    pub async fn publish_version_with_bundle(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let version = self
            .create_version(bundle, rules, self.main_head()?)
            .await?;
        self.set_main_head(version).await
    }

    /// `bundle` is not looked into: `create_change_request` checks the files first.
    pub async fn create_change_request_with_bundle(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        parent: VersionHash,
        title: String,
        summary: String,
    ) -> Result<OpHash, ToolNodeError> {
        let version = self.create_version(bundle, rules, Some(parent)).await?;
        self.publish(VersionOp::ChangeRequest {
            version,
            title,
            summary,
        })
        .await
    }

    /// `bundle` is what was requested, or that as the author changed it.
    pub(super) async fn merge_change_request(
        &self,
        request: ChangeRequest,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        self.require_bundle(bundle).await?;
        let requested = request.version;
        self.copy_history_to_own_log(requested.hash()).await?;

        let main_moved_to = self
            .main_head()?
            .filter(|head| *head != request.merge_base.hash());
        let is_as_requested = (requested.bundle, requested.rules) == (bundle, rules);
        if is_as_requested && main_moved_to.is_none() {
            return self.set_main_head(requested.hash()).await;
        }
        let parents = main_moved_to.into_iter().chain([requested.hash()]);
        let version = self.create_version(bundle, rules, parents).await?;
        self.set_main_head(version).await
    }

    pub(super) async fn publish_decline(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.publish(VersionOp::Decline { change_request }).await
    }

    pub(super) async fn publish_withdrawal(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.publish(VersionOp::Withdraw { change_request }).await
    }

    /// So that the author's log is enough to follow `main`.
    async fn copy_history_to_own_log(&self, version: VersionHash) -> Result<(), ToolNodeError> {
        let versions = &self.store.versions;
        for missing in versions.history_missing_from_log_of(&self.me, version)? {
            self.publish(VersionOp::Version(missing)).await?;
        }
        Ok(())
    }

    fn main_head(&self) -> Result<Option<VersionHash>, StoreError> {
        Ok(self.list_versions()?.last().map(Version::hash))
    }

    async fn set_main_head(&self, version: VersionHash) -> Result<VersionHash, ToolNodeError> {
        let set_head = VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
        };
        self.publish(set_head).await?;
        Ok(version)
    }

    async fn create_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        parents: impl IntoIterator<Item = VersionHash>,
    ) -> Result<VersionHash, ToolNodeError> {
        self.require_bundle(bundle).await?;
        let version = Version {
            bundle,
            rules,
            parents: parents.into_iter().collect(),
        };
        let hash = version.hash();
        self.publish(VersionOp::Version(version)).await?;
        Ok(hash)
    }

    async fn publish(&self, version_op: VersionOp) -> Result<OpHash, ToolNodeError> {
        self.store
            .versions
            .validate_version_op_to_write(&self.me, &version_op)?;
        let publishing = self.topic.publish(version_op.clone());
        publish_and_ingest(
            &self.store,
            &self.store.tool().versions_topic_id(),
            &version_op,
            super::ingest_version,
            publishing,
        )
        .await
    }

    async fn require_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::BundleNotHere(bundle)),
            Err(error) => Err(ToolNodeError::blobs(error)),
        }
    }
}

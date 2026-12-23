use tool::{BundleHash, OpHash, RulesHash, VersionHash};
use tool_store::{Branch, Rejection, StoreError, Version, VersionOp, VersionRejection};

use super::VersionsTopic;
use crate::{ToolNodeError, take_in::publish_and_take_in};

impl VersionsTopic {
    /// As the tool's author. The bundle must be on this device.
    pub async fn publish_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let version = self
            .create_version(bundle, rules, self.main_head()?)
            .await?;
        self.set_main_head(version).await
    }

    /// As anyone but the tool's author. The bundle must be on this device.
    pub async fn create_change_request(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        parent: VersionHash,
    ) -> Result<OpHash, ToolNodeError> {
        let version = self.create_version(bundle, rules, Some(parent)).await?;
        self.publish(VersionOp::ChangeRequest { version }).await
    }

    /// Merges a change request into `main`, as the tool's author. `bundle` is
    /// the result: what was requested, or that as the author changed it.
    pub async fn accept_change_request(
        &self,
        change_request: OpHash,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let request = self
            .list_change_requests()?
            .into_iter()
            .find(|request| request.hash == change_request)
            .ok_or_else(|| {
                StoreError::Rejected(Rejection::from(VersionRejection::AnswersNothing))
            })?;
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

    /// As the tool's author.
    pub async fn decline_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.publish(VersionOp::Decline { change_request }).await
    }

    /// So that nobody needs another log than the author's to follow `main`.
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

    async fn require_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::BundleNotHere(bundle)),
            Err(error) => Err(ToolNodeError::blobs(error)),
        }
    }
}

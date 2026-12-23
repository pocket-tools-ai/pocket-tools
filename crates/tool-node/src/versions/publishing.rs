use tool::{BundleHash, OpHash, RulesHash, VersionHash};
use tool_store::{Branch, Rejection, StoreError, Version, VersionOp, VersionRejection};

use super::VersionsTopic;
use crate::{ToolNodeError, take_in::publish_and_take_in};

impl VersionsTopic {
    /// Makes this bundle, whose rules have this hash, the tool's newest
    /// version, as its author. The bundle must be on this device, and
    /// travels with it.
    pub async fn publish_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let version = self.create_version(bundle, rules, self.main()?).await?;
        self.set_main(version).await
    }

    /// Asks the tool's author for a change: this bundle, whose rules have
    /// this hash, made from the version `parent`. The bundle must be on this
    /// device, and travels with the request. Resolves with the request's
    /// hash.
    pub async fn create_change_request(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        parent: VersionHash,
    ) -> Result<OpHash, ToolNodeError> {
        let version = self.create_version(bundle, rules, Some(parent)).await?;
        self.publish(VersionOp::ChangeRequest { version }).await
    }

    /// Takes a change request in, as the tool's author, with this bundle as
    /// the tool's newest version. If that is what it asks for and nothing
    /// was published since, it is the very version it asks for. Otherwise it
    /// is one made from both.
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
        let (main, asked) = (self.main()?, request.version);
        let as_asked = (asked.bundle, asked.rules) == (bundle, rules);
        if as_asked && main == Some(request.base.hash()) {
            self.has_bundle(bundle).await?;
            return self.set_main(asked.hash()).await;
        }
        let parents = main.into_iter().chain([asked.hash()]);
        let version = self.create_version(bundle, rules, parents).await?;
        self.set_main(version).await
    }

    /// Turns down a change request, as the tool's author. Resolves with the
    /// decline's hash.
    pub async fn decline_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.publish(VersionOp::Decline { change_request }).await
    }

    /// The version the head of `main` is at.
    fn main(&self) -> Result<Option<VersionHash>, StoreError> {
        Ok(self.list_versions()?.last().map(Version::hash))
    }

    async fn set_main(&self, version: VersionHash) -> Result<VersionHash, ToolNodeError> {
        let head = VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
        };
        self.publish(head).await?;
        Ok(version)
    }

    async fn create_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        parents: impl IntoIterator<Item = VersionHash>,
    ) -> Result<VersionHash, ToolNodeError> {
        self.has_bundle(bundle).await?;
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

    /// Refused unless the whole bundle is on this device.
    async fn has_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::BundleNotHere(bundle)),
            Err(error) => Err(ToolNodeError::blobs(error)),
        }
    }
}

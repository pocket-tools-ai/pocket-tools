use tool::{BundleHash, OpHash, RulesHash, VersionHash};
use tool_store::{
    Carried, ChangeRequest, Rejection, StoreError, Version, VersionOp, VersionRejection,
};

use super::VersionsTopic;
use crate::{ToolNodeError, take_in::publish_and_take_in};

impl VersionsTopic {
    /// Publishes a version of the tool, as its author: this bundle, whose
    /// rules have this hash, made from the newest one and, if it takes a
    /// change request in, from the version that one asks for. The bundle
    /// must be on this device: the version names it, and it travels with
    /// it. Resolves with the version's hash.
    pub async fn publish_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        takes_in: Option<OpHash>,
    ) -> Result<VersionHash, ToolNodeError> {
        self.has_bundle(bundle).await?;
        let carried = match takes_in {
            Some(request) => self.taking_in(request, bundle, rules)?,
            None => Carried::from(Version {
                bundle,
                rules,
                parents: self.newest()?.into_iter().collect(),
            }),
        };
        let version = carried.head().hash();
        self.publish(VersionOp::Version(carried)).await?;
        Ok(version)
    }

    /// Asks the tool's author for a change: the whole edited bundle, whose
    /// rules have this hash, made from the version `made_from`. The bundle
    /// must be on this device, and travels with the request. Resolves with
    /// the request's hash.
    pub async fn request_change(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        made_from: VersionHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.has_bundle(bundle).await?;
        let version = Version {
            bundle,
            rules,
            parents: vec![made_from],
        };
        self.publish(VersionOp::ChangeRequest(version.into())).await
    }

    fn newest(&self) -> Result<Option<VersionHash>, StoreError> {
        Ok(self.list_versions()?.last().map(Version::hash))
    }

    /// What brings `main` to this bundle with the request in it. If nothing
    /// was published since what it was made from, and the bundle is as it
    /// asked, that is the very version it asks for. Otherwise it is one made
    /// from both.
    fn taking_in(
        &self,
        request: OpHash,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<Carried, ToolNodeError> {
        let requests = self.list_change_requests()?;
        let ChangeRequest { carried, base, .. } = requests
            .into_iter()
            .find(|asked| asked.hash == request)
            .ok_or_else(|| {
                StoreError::Rejected(Rejection::from(VersionRejection::AnswersNothing))
            })?;
        let newest = self.newest()?;
        let asked = carried.head();
        if newest == Some(base.hash()) && (asked.bundle, asked.rules) == (bundle, rules) {
            return Ok(carried);
        }
        let parents = newest.into_iter().chain([asked.hash()]).collect();
        let version = Version {
            bundle,
            rules,
            parents,
        };
        Ok(Carried::new(carried.into(), version))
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

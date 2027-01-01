use tool::{BundleHash, OpHash, RulesHash, VersionHash};
use tool_store::{Branch, ChangeRequest, StoreError, Version, VersionOp};

use super::{IsByAnAuthor, VersionsTopic, ingest_version};
use crate::{ToolNodeError, open_topic::publish_unencrypted, p2panda_ids::op_hash};

impl VersionsTopic {
    /// `bundle` is not looked into: `publish_new_version` checks the files first.
    pub async fn publish_version_with_bundle(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let current = self.current_version()?.map(|current| current.hash());
        self.publish_in_place_of(current, current, bundle, rules)
            .await
    }

    /// Made from `parents`, whose whole past it copies to this author's log.
    pub(super) async fn publish_in_place_of(
        &self,
        takes_place_of: impl IntoIterator<Item = VersionHash>,
        parents: impl IntoIterator<Item = VersionHash>,
        bundle: BundleHash,
        rules: RulesHash,
    ) -> Result<VersionHash, ToolNodeError> {
        let parents: Vec<VersionHash> = parents.into_iter().collect();
        for parent in &parents {
            self.copy_history_to_own_log(*parent).await?;
        }
        let version = self.create_version(bundle, rules, parents).await?;
        self.set_main_head(version, takes_place_of).await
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
        let current = self.current_version()?.map(|current| current.hash());
        let main_moved_to = current.filter(|current| *current != request.merge_base.hash());
        let is_as_requested = (requested.bundle, requested.rules) == (bundle, rules);
        if is_as_requested && main_moved_to.is_none() {
            self.copy_history_to_own_log(requested.hash()).await?;
            return self.set_main_head(requested.hash(), current).await;
        }
        let parents = main_moved_to.into_iter().chain([requested.hash()]);
        self.publish_in_place_of(current, parents, bundle, rules)
            .await
    }

    pub(super) async fn publish_decline(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        let seen_author_changes = self.authors.seen_changes().await?;
        self.publish(VersionOp::Decline {
            change_request,
            seen_author_changes,
        })
        .await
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

    /// The one this device runs or, if it has published others after it, the last of
    /// those.
    pub(super) fn current_version(&self) -> Result<Option<Version>, StoreError> {
        let main = self.main_history()?;
        let running = self.store.tool().bundle().hash();
        let Some(running) = main.iter().rfind(|one| one.version.bundle == running) else {
            return Ok(main.iter().next_back().map(|one| one.version.clone()));
        };
        let running_hash = running.version.hash();
        let mine_after = main.iter().rfind(|one| {
            one.published_by == self.me && main.before(&one.version.hash()).contains(&running_hash)
        });
        Ok(Some(mine_after.unwrap_or(running).version.clone()))
    }

    async fn set_main_head(
        &self,
        version: VersionHash,
        takes_place_of: impl IntoIterator<Item = VersionHash>,
    ) -> Result<VersionHash, ToolNodeError> {
        let set_head = VersionOp::SetBranchHead {
            branch: Branch::Main,
            version,
            takes_place_of: takes_place_of.into_iter().collect(),
            seen_author_changes: self.authors.seen_changes().await?,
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

    pub(super) async fn publish(&self, version_op: VersionOp) -> Result<OpHash, ToolNodeError> {
        self.store
            .versions
            .validate_version_op_to_write(&self.me, &version_op)?;
        let _publishing = self.publishing.lock().await;
        let signed_with = publish_unencrypted(&self.importer, version_op.clone()).await?;
        let is_by_an_author = IsByAnAuthor(version_op.seen_author_changes().is_some());
        ingest_version(&self.store, &version_op, is_by_an_author, &signed_with)?;
        Ok(op_hash(&signed_with))
    }

    async fn require_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs.read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::BundleNotHere(bundle)),
            Err(error) => Err(ToolNodeError::blobs(error)),
        }
    }
}

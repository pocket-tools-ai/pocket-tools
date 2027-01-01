//! Two authors may publish at once, each on their own device. Every device stays on
//! the one it has until an author publishes a version made from both.

use std::{sync::Arc, time::Duration};

use tool::{Tool, ToolBundle, VersionHash};
use tool_store::{StoreError, Version};

use super::{BundlesToMerge, VersionRefusal, VersionsTopic};
use crate::{ToolNode, ToolNodeError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionToMerge {
    pub version: Version,
    /// The last that it and the one this device runs come from.
    pub merge_base: Version,
}

impl VersionsTopic {
    /// One at a time, also if more were published at once.
    pub fn version_to_merge(&self) -> Result<Option<VersionToMerge>, StoreError> {
        let Some(current) = self.current_version()? else {
            return Ok(None);
        };
        let main = self.main_history()?;
        let current = current.hash();
        let other = main.newest().into_iter().find(|newest| {
            let hash = newest.version.hash();
            hash != current && !main.before(&hash).contains(&current)
        });
        let Some(other) = other else {
            return Ok(None);
        };
        let merge_base = self
            .store
            .versions
            .last_common_version(current, other.version.hash())?;
        Ok(merge_base.map(|merge_base| VersionToMerge {
            version: other.version.clone(),
            merge_base,
        }))
    }

    pub(super) fn require_nothing_to_merge(&self) -> Result<(), ToolNodeError> {
        match self.version_to_merge()? {
            Some(_) => Err(VersionRefusal::HasVersionsToMerge.into()),
            None => Ok(()),
        }
    }

    /// `files` put `other` and the version this device runs into one.
    pub async fn publish_merge(
        &self,
        other: VersionHash,
        files: ToolBundle,
    ) -> Result<Arc<Tool>, ToolNodeError> {
        self.require_author(VersionRefusal::OnlyAuthorsPublish)?;
        let to_merge = self.version_to_merge()?;
        let to_merge = to_merge.filter(|to_merge| to_merge.version.hash() == other);
        let Some(VersionToMerge { version: other, .. }) = to_merge else {
            return Err(VersionRefusal::NothingToMerge.into());
        };
        let current = self.current_version()?;
        let current = current.ok_or(VersionRefusal::NothingToMerge)?;
        let other_files = self.blobs.read_bundle(other.bundle).await;
        let other_files = other_files.map_err(ToolNodeError::blobs)?;
        let other_files = other_files.ok_or(VersionRefusal::ChangeNotArrived)?;
        let merged = self
            .compile_to_publish(files.as_merge_of(self.store.tool(), &other_files))
            .await?;
        let (bundle, _kept) = self.store_bundle(&merged).await?;
        // In the same order on every device: two authors who merge alike publish
        // the same version.
        let mut both = [current.hash(), other.hash()];
        both.sort();
        self.publish_in_place_of(both, both, bundle, merged.rules_hash())
            .await?;
        Ok(merged)
    }
}

impl ToolNode {
    pub async fn versions_to_merge(
        &self,
        timeout: Duration,
    ) -> Result<(VersionHash, BundlesToMerge), ToolNodeError> {
        self.versions()
            .require_author(VersionRefusal::OnlyAuthorsPublish)?;
        let to_merge = self.versions().version_to_merge()?;
        let VersionToMerge {
            version,
            merge_base,
        } = to_merge.ok_or(VersionRefusal::NothingToMerge)?;
        let bundles = self
            .bundles_to_merge(&merge_base, &version, timeout)
            .await?;
        Ok((version.hash(), bundles))
    }
}

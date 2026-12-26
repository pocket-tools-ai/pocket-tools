//! What a device knows of a tool's versions and change requests, apart from
//! the node that read it: it can be kept, and shown, once the node closes.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use iroh_blobs::Hash;
use serde::Serialize;
use tool::{Author, BundleHash, OpHash, is_written_only_by_the_app};
use tool_store::{ChangeRequest, RequestState, StoreError, Version};

use super::VersionsTopic;
use crate::Blobs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownVersions {
    /// Oldest first.
    pub versions: Vec<Version>,
    me: Author,
    is_author: bool,
    /// Oldest first.
    change_requests: Vec<ChangeRequest>,
    /// The bundles of the change requests that are on this device. Nothing
    /// reads them: one more makes this differ from before, which is how
    /// whoever shows it is told that a request's files can be shown.
    arrived_bundles: HashSet<BundleHash>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestInfo {
    pub hash: OpHash,
    pub timestamp: u64,
    pub state: RequestState,
    pub changes_rules: bool,
    /// The author has published other versions since it was made.
    pub is_behind_main: bool,
    /// Nothing until its bundle and the one it changes have arrived.
    pub changed_files: Option<Vec<String>>,
}

impl VersionsTopic {
    /// Everything there is now. It differs from before also when the bundle
    /// of a change request arrives.
    pub async fn known_versions(&self) -> Result<KnownVersions, StoreError> {
        let change_requests = self.list_change_requests()?;
        let mut arrived_bundles = HashSet::new();
        for request in &change_requests {
            for bundle in [request.version.bundle, request.merge_base.bundle] {
                if self.blobs.bundle_files(bundle).await.is_some() {
                    arrived_bundles.insert(bundle);
                }
            }
        }
        Ok(KnownVersions {
            versions: self.list_versions()?,
            me: self.me,
            is_author: self.is_author(),
            change_requests,
            arrived_bundles,
        })
    }
}

impl KnownVersions {
    /// The requests that wait for this device to answer them, as the tool's
    /// author, newest first: none on anyone else's. What each changes is read
    /// from `blobs`, the device's.
    pub async fn change_requests_to_answer(&self, blobs: &Blobs) -> Vec<ChangeRequestInfo> {
        let mut to_answer = Vec::new();
        if !self.is_author {
            return to_answer;
        }
        let newest_first = self.change_requests.iter().rev();
        for request in newest_first.filter(|request| request.state == RequestState::Waiting) {
            to_answer.push(self.info(request, blobs).await);
        }
        to_answer
    }

    /// The newest request this device asked the author for, answered or not.
    pub async fn my_newest_change_request(&self, blobs: &Blobs) -> Option<ChangeRequestInfo> {
        let mut newest_first = self.change_requests.iter().rev();
        let mine = newest_first.find(|request| request.author == self.me)?;
        Some(self.info(mine, blobs).await)
    }

    async fn info(&self, request: &ChangeRequest, blobs: &Blobs) -> ChangeRequestInfo {
        let ChangeRequest {
            merge_base,
            version: requested,
            ..
        } = request;
        let newest = self.versions.last();
        ChangeRequestInfo {
            hash: request.hash,
            timestamp: request.timestamp,
            state: request.state,
            changes_rules: merge_base.rules != requested.rules,
            is_behind_main: newest.is_some_and(|newest| newest != merge_base),
            changed_files: changed_files(blobs, merge_base.bundle, requested.bundle).await,
        }
    }
}

/// The files whose contents differ between two bundles, the app's own left
/// out, once both lists of files are on this device.
async fn changed_files(
    blobs: &Blobs,
    before: BundleHash,
    after: BundleHash,
) -> Option<Vec<String>> {
    let files = async |bundle| -> Option<BTreeMap<String, Hash>> {
        let collection = blobs.bundle_files(bundle).await?;
        Some(collection.iter().cloned().collect())
    };
    let (before, after) = (files(before).await?, files(after).await?);
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let changed = paths
        .into_iter()
        .filter(|path| !is_written_only_by_the_app(path))
        .filter(|path| before.get(*path) != after.get(*path));
    Some(changed.cloned().collect())
}

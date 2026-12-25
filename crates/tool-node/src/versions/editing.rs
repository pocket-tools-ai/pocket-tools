//! Changing a tool, with the whole edited bundle. Its author publishes a new
//! version, for everyone. Anyone else creates a change request, which runs
//! nowhere, not even on their own device, until the author accepts it, as it
//! was asked or changed, and so publishes it as a version.

use std::sync::Arc;

use tool::{BundleHash, OpHash, Tool, ToolBundle};
use tool_store::{ChangeRequest, MAX_BLOB_BYTES, RequestState};

use super::{VersionRefusal, VersionsTopic, compile};
use crate::ToolNodeError;

impl VersionsTopic {
    /// Whether this device made the tool, and so alone publishes its
    /// versions.
    pub fn is_author(&self) -> bool {
        self.store.tool().genesis().author == self.me
    }

    /// Publishes the tool as this device runs it, as its author, who just
    /// made it; gives the hash of its bundle.
    pub async fn publish_first_version(&self) -> Result<BundleHash, ToolNodeError> {
        let tool = self.store.tool();
        // Kept until the version names it.
        let (bundle, _kept) = self
            .blobs
            .put_bundle(tool.bundle())
            .await
            .map_err(ToolNodeError::blobs)?;
        self.publish_version_with_bundle(bundle, tool.rules_hash())
            .await?;
        Ok(bundle)
    }

    /// Publishes these files as the tool's newest version, for everyone, as
    /// its author. Gives the tool they make, for this device to move to.
    pub async fn publish_new_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        if !self.is_author() {
            return Err(VersionRefusal::OnlyTheAuthorPublishes.into());
        }
        let next = self.next_version(files).await?;
        let (bundle, _kept) = self
            .blobs
            .put_bundle(next.bundle())
            .await
            .map_err(ToolNodeError::blobs)?;
        self.publish_version_with_bundle(bundle, next.rules_hash())
            .await?;
        Ok(next)
    }

    /// Asks the tool's author to make these files its newest version, as
    /// anyone but them. It says nothing of what it changes: the author's own
    /// side tells them.
    pub async fn create_change_request(&self, files: ToolBundle) -> Result<OpHash, ToolNodeError> {
        if self.is_author() {
            return Err(VersionRefusal::TheAuthorAsksNobody.into());
        }
        let next = self.next_version(files).await?;
        let running = self.store.tool().bundle().hash();
        let parent = self
            .list_versions()?
            .into_iter()
            .rfind(|version| version.bundle == running)
            .ok_or(VersionRefusal::RunningVersionNotArrived)?;
        let (bundle, _kept) = self
            .blobs
            .put_bundle(next.bundle())
            .await
            .map_err(ToolNodeError::blobs)?;
        self.create_change_request_with_bundle(bundle, next.rules_hash(), parent.hash())
            .await
    }

    /// Accepts a waiting change request, as the tool's author: `files`, the
    /// request as the author tried and maybe changed it, become the tool's
    /// newest version, for everyone. Gives the tool they make, for this device
    /// to move to.
    pub async fn accept_change_request(
        &self,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<Arc<Tool>, ToolNodeError> {
        let request = self.waiting_change_request(change_request)?;
        let next = self.next_version(files).await?;
        let (bundle, _kept) = self
            .blobs
            .put_bundle(next.bundle())
            .await
            .map_err(ToolNodeError::blobs)?;
        self.merge_change_request(request, bundle, next.rules_hash())
            .await?;
        Ok(next)
    }

    /// Turns a waiting change request down, as the tool's author.
    pub async fn decline_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.waiting_change_request(change_request)?;
        self.publish_decline(change_request).await
    }

    /// The waiting request with this hash, for the tool's author alone.
    pub(super) fn waiting_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<ChangeRequest, ToolNodeError> {
        if !self.is_author() {
            return Err(VersionRefusal::NotTheAuthor.into());
        }
        let is_it = |request: &ChangeRequest| {
            request.hash == change_request && request.state == RequestState::Waiting
        };
        let request = self.list_change_requests()?.into_iter().find(is_it);
        Ok(request.ok_or(VersionRefusal::NotWaitingForAnAnswer)?)
    }

    /// These files as the version after the one this device runs. Refused if
    /// it is that one again, or a file is larger than a blob may be.
    async fn next_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        let running = self.store.tool();
        let next = files.as_version_after(running);
        let too_large = |contents: &Vec<u8>| contents.len() as u64 > MAX_BLOB_BYTES;
        if let Some((path, _)) = next
            .files()
            .iter()
            .find(|(_, contents)| too_large(contents))
        {
            return Err(VersionRefusal::FileTooLarge(path.clone()).into());
        }
        if next.hash() == running.bundle().hash() {
            return Err(VersionRefusal::NothingChanged.into());
        }
        let next = compile(next).await?.map_err(VersionRefusal::NotATool)?;
        Ok(Arc::new(next))
    }
}

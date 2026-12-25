//! Editing a tool. Whoever has a tool can edit it, with the whole edited
//! bundle. The author's edit is the tool's newest version, for everyone.
//! Anyone else's goes to the author as a change request, and runs nowhere,
//! not even on their own device, until the author accepts it, as it was asked
//! or changed, and so publishes it as a version.

use std::sync::Arc;

use tool::{BundleHash, OpHash, Tool, ToolBundle};
use tool_store::{ChangeRequest, MAX_BLOB_BYTES, RequestState};

use super::{VersionRefusal, VersionsTopic, compile};
use crate::ToolNodeError;

/// What became of an edit.
#[derive(Clone, Debug, PartialEq)]
pub enum EditOutcome {
    /// The author's: it is the tool's newest version, for this device to
    /// move to.
    Published(Arc<Tool>),
    /// Anyone else's: it went to the author.
    Requested,
}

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
        self.publish_version(bundle, tool.rules_hash()).await?;
        Ok(bundle)
    }

    /// Edits the tool with these files. A change request says nothing of
    /// what it changes: the author's own side tells them.
    pub async fn edit(&self, files: ToolBundle) -> Result<EditOutcome, ToolNodeError> {
        let next = self.next_version(files).await?;
        let (bundle, _kept) = self
            .blobs
            .put_bundle(next.bundle())
            .await
            .map_err(ToolNodeError::blobs)?;
        if self.is_author() {
            self.publish_version(bundle, next.rules_hash()).await?;
            return Ok(EditOutcome::Published(next));
        }
        let running = self.store.tool().bundle().hash();
        let parent = self
            .list_versions()?
            .into_iter()
            .rfind(|version| version.bundle == running)
            .ok_or(VersionRefusal::RunningVersionNotArrived)?;
        self.create_change_request(bundle, next.rules_hash(), parent.hash())
            .await?;
        Ok(EditOutcome::Requested)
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

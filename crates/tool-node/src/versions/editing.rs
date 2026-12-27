use std::sync::Arc;

use iroh_blobs::api::TempTag;
use tool::{BundleHash, OpHash, Tool, ToolBundle};
use tool_store::{ChangeRequest, MAX_BLOB_BYTES, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, RequestState};

use super::{VersionRefusal, VersionsTopic, compile};
use crate::ToolNodeError;

impl VersionsTopic {
    pub fn is_author(&self) -> bool {
        self.store.tool().genesis().author == self.me
    }

    pub async fn publish_first_version(&self) -> Result<BundleHash, ToolNodeError> {
        let tool = self.store.tool();
        let (bundle, _kept) = self.store_bundle(tool).await?;
        self.publish_version_with_bundle(bundle, tool.rules_hash())
            .await?;
        Ok(bundle)
    }

    pub async fn publish_new_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        if !self.is_author() {
            return Err(VersionRefusal::OnlyTheAuthorPublishes.into());
        }
        let next = self.next_version(files).await?;
        let (bundle, _kept) = self.store_bundle(&next).await?;
        self.publish_version_with_bundle(bundle, next.rules_hash())
            .await?;
        Ok(next)
    }

    /// `title` and `summary` are what whoever asks names it and says it does. The
    /// author's own coding agent still tells them from its files, since those
    /// words are a stranger's.
    pub async fn create_change_request(
        &self,
        files: ToolBundle,
        title: String,
        summary: String,
    ) -> Result<OpHash, ToolNodeError> {
        let running = self.store.tool().bundle().hash();
        self.create_change_request_on(running, files, title, summary)
            .await
    }

    /// `authors_version` need not be the bundle the node runs: someone may run a
    /// customization of the tool, which no version names.
    pub async fn create_change_request_on(
        &self,
        authors_version: BundleHash,
        files: ToolBundle,
        title: String,
        summary: String,
    ) -> Result<OpHash, ToolNodeError> {
        if self.is_author() {
            return Err(VersionRefusal::TheAuthorAsksNobody.into());
        }
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(VersionRefusal::TitleTooLong.into());
        }
        if summary.chars().count() > MAX_SUMMARY_CHARS {
            return Err(VersionRefusal::SummaryTooLong.into());
        }
        let parent = self
            .list_versions()?
            .into_iter()
            .rfind(|published| published.bundle == authors_version)
            .ok_or(VersionRefusal::VersionNotArrived)?;
        let made_on = match self.blobs.read_bundle(authors_version).await {
            Ok(Some(bundle)) => compile(bundle).await?.map_err(VersionRefusal::NotATool)?,
            Ok(None) => return Err(ToolNodeError::BundleNotHere(authors_version)),
            Err(error) => return Err(ToolNodeError::blobs(error)),
        };
        let next = self.version_after(&made_on, files).await?;
        let (bundle, _kept) = self.store_bundle(&next).await?;
        self.create_change_request_with_bundle(
            bundle,
            next.rules_hash(),
            parent.hash(),
            title,
            summary,
        )
        .await
    }

    /// `files` is the request as the author tried it, and maybe changed it.
    pub async fn accept_change_request(
        &self,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<Arc<Tool>, ToolNodeError> {
        let request = self.waiting_change_request(change_request)?;
        let next = self.next_version(files).await?;
        let (bundle, _kept) = self.store_bundle(&next).await?;
        self.merge_change_request(request, bundle, next.rules_hash())
            .await?;
        Ok(next)
    }

    pub async fn decline_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        self.waiting_change_request(change_request)?;
        self.publish_decline(change_request).await
    }

    /// Only one this device asked for, while it waits for an answer.
    pub async fn withdraw_change_request(
        &self,
        change_request: OpHash,
    ) -> Result<OpHash, ToolNodeError> {
        let request = self
            .list_change_requests()?
            .into_iter()
            .find(|request| request.hash == change_request)
            .ok_or(VersionRefusal::NotWaitingForAnAnswer)?;
        if request.author != self.me {
            return Err(VersionRefusal::NotWhoAsked.into());
        }
        if request.state != RequestState::Waiting {
            return Err(VersionRefusal::NotWaitingForAnAnswer.into());
        }
        self.publish_withdrawal(change_request).await
    }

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

    /// Kept only while the tag is held: by then a version has to name it.
    async fn store_bundle(&self, tool: &Tool) -> Result<(BundleHash, TempTag), ToolNodeError> {
        let stored = self.blobs.put_bundle(tool.bundle()).await;
        stored.map_err(ToolNodeError::blobs)
    }

    async fn next_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        self.version_after(self.store.tool(), files).await
    }

    async fn version_after(
        &self,
        previous: &Tool,
        files: ToolBundle,
    ) -> Result<Arc<Tool>, ToolNodeError> {
        let next = files.as_version_after(previous);
        let too_large = |contents: &Vec<u8>| contents.len() as u64 > MAX_BLOB_BYTES;
        if let Some((path, _)) = next
            .files()
            .iter()
            .find(|(_, contents)| too_large(contents))
        {
            return Err(VersionRefusal::FileTooLarge(path.clone()).into());
        }
        if next.hash() == previous.bundle().hash() {
            return Err(VersionRefusal::NothingChanged.into());
        }
        let next = compile(next).await?.map_err(VersionRefusal::NotATool)?;
        Ok(Arc::new(next))
    }
}

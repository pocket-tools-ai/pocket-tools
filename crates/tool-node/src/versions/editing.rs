use std::sync::Arc;

use iroh_blobs::api::TempTag;
use tool::{BundleHash, OpHash, Tool, ToolBundle};
use tool_store::{ChangeRequest, MAX_BLOB_BYTES, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, RequestState};

use super::{VersionRefusal, VersionsTopic, compile};
use crate::ToolNodeError;

impl VersionsTopic {
    pub async fn publish_first_version(&self) -> Result<BundleHash, ToolNodeError> {
        let tool = self.store.tool();
        let (bundle, _kept) = self.store_bundle(tool).await?;
        self.publish_version_with_bundle(bundle, tool.rules_hash())
            .await?;
        Ok(bundle)
    }

    pub async fn publish_new_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        self.require_author(VersionRefusal::OnlyAuthorsPublish)?;
        self.require_newest_version()?;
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
        if self.is_author()? {
            return Err(VersionRefusal::AuthorsAskNobody.into());
        }
        if title.chars().count() > MAX_TITLE_CHARS {
            return Err(VersionRefusal::TitleTooLong.into());
        }
        if summary.chars().count() > MAX_SUMMARY_CHARS {
            return Err(VersionRefusal::SummaryTooLong.into());
        }
        let running = self.store.tool().bundle().hash();
        let parent = self
            .list_versions()?
            .into_iter()
            .rfind(|published| published.bundle == running)
            .ok_or(VersionRefusal::VersionNotArrived)?;
        let next = self.next_version(files).await?;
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
        // It may be made from the other one, which only a merge takes in whole.
        if self.version_to_merge()?.is_some() {
            return Err(VersionRefusal::HasVersionsToMerge.into());
        }
        self.require_newest_version()?;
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
        self.require_author(VersionRefusal::OnlyAuthorsAnswer)?;
        let is_it = |request: &ChangeRequest| {
            request.hash == change_request && request.state == RequestState::Waiting
        };
        let request = self.list_change_requests()?.into_iter().find(is_it);
        Ok(request.ok_or(VersionRefusal::NotWaitingForAnAnswer)?)
    }

    /// Kept only while the tag is held: by then a version has to name it.
    pub(super) async fn store_bundle(
        &self,
        tool: &Tool,
    ) -> Result<(BundleHash, TempTag), ToolNodeError> {
        let stored = self.blobs.put_bundle(tool.bundle()).await;
        stored.map_err(ToolNodeError::blobs)
    }

    /// Or what the others published since would be left out.
    fn require_newest_version(&self) -> Result<(), ToolNodeError> {
        let current = self.current_version()?;
        let newer = match current {
            Some(current) => self.newest_version_from(current.bundle)?,
            None => None,
        };
        match newer {
            Some(_) => Err(VersionRefusal::NotTheNewestVersion.into()),
            None => Ok(()),
        }
    }

    pub(super) async fn next_version(&self, files: ToolBundle) -> Result<Arc<Tool>, ToolNodeError> {
        let next = files.as_version_after(self.store.tool());
        if next.hash() == self.store.tool().bundle().hash() {
            return Err(VersionRefusal::NothingChanged.into());
        }
        self.compile_to_publish(next).await
    }

    pub(super) async fn compile_to_publish(
        &self,
        next: ToolBundle,
    ) -> Result<Arc<Tool>, ToolNodeError> {
        let too_large = |contents: &Vec<u8>| contents.len() as u64 > MAX_BLOB_BYTES;
        if let Some((path, _)) = next
            .files()
            .iter()
            .find(|(_, contents)| too_large(contents))
        {
            return Err(VersionRefusal::FileTooLarge(path.clone()).into());
        }
        let next = compile(next).await?.map_err(VersionRefusal::NotATool)?;
        Ok(Arc::new(next))
    }
}

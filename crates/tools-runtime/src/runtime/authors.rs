//! Whoever made a tool is its only author until they accept someone who asks to be
//! one. Then they are alike: each publishes versions, answers what others propose,
//! leads the invite link and says who else is an author.

use std::sync::Arc;

use serde::Serialize;
use tool::{
    Author, BlobHash, BundleHash, OpHash, Tool, ToolBundle, ToolId, VersionHash, api::Base64,
};
use tool_node::{AuthorInfo, AuthorRequestInfo, BundlesToMerge, KnownVersions, Person, ToolNode};

use super::{ToolsRuntime, ToolsRuntimeError, change_requests::BUNDLE_TIMEOUT};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolAuthors {
    pub authors: Vec<AuthorInfo>,
    /// The person asked to be one, and no author has answered.
    pub is_waiting_to_be_author: bool,
}

impl ToolsRuntime {
    /// As this device knows them, with the tool open or closed.
    pub(super) fn authors_of(&self, tool: &Tool) -> Result<Vec<Author>, ToolsRuntimeError> {
        let dir = self.data_folder.network_dir(tool.network_id())?;
        let authors = tool_node::tool_authors_in(&dir)?;
        Ok(if authors.is_empty() {
            vec![tool.genesis().author]
        } else {
            authors
        })
    }

    pub fn is_author(&self, tool: &Tool) -> Result<bool, ToolsRuntimeError> {
        Ok(self.authors_of(tool)?.contains(&self.me()?))
    }

    pub async fn tool_authors(&self, tool_id: ToolId) -> Result<ToolAuthors, ToolsRuntimeError> {
        let known = self.read_known_versions(tool_id).await?;
        Ok(ToolAuthors {
            authors: known.authors,
            is_waiting_to_be_author: known.is_waiting_to_be_author,
        })
    }

    /// Empty for someone else's tool.
    pub fn author_requests(
        &self,
        tool_id: ToolId,
    ) -> Result<Vec<AuthorRequestInfo>, ToolsRuntimeError> {
        let known = self.known_versions_of(tool_id)?;
        Ok(known.map_or_else(Vec::new, |known| known.author_requests))
    }

    async fn my_profile(&self) -> Result<Person, ToolsRuntimeError> {
        let avatar = self.identity_avatar_jpeg().await?;
        Ok(Person {
            name: self.identity_name().await?.unwrap_or_default(),
            avatar_jpeg: avatar.map(|Base64(jpeg)| jpeg),
        })
    }

    /// For those they share the tool with, and for none before: whoever has the tool
    /// or its link can read it, and the relay too.
    pub(super) async fn share_my_profile_in(
        &self,
        tool_id: ToolId,
    ) -> Result<(), ToolsRuntimeError> {
        let me = self.my_profile().await?;
        self.change_versions_of(tool_id, async |node| {
            node.versions().share_profile(me).await
        })
        .await
    }

    /// Once the person changes it, in the tools where they had said it.
    pub(super) fn start_updating_my_shared_profile(&self) {
        let has_said = |known: &KnownVersions| {
            let mut authors = known.authors.iter();
            authors.any(|author| author.is_me && author.name.is_some())
        };
        let known = self.known_versions.borrow();
        let said_in: Vec<ToolId> = known
            .iter()
            .filter(|(_, known)| has_said(known))
            .map(|(tool_id, _)| *tool_id)
            .collect();
        drop(known);
        let tools = self.clone();
        tokio::spawn(async move {
            for tool_id in said_in {
                if let Err(error) = tools.share_my_profile_in(tool_id).await {
                    log::warn!("{tool_id} still has the person as they were: {error}");
                }
            }
        });
    }

    /// As `AuthorInfo` or `AuthorRequestInfo` names it.
    pub async fn author_avatar_jpeg(&self, avatar: BlobHash) -> Option<Base64> {
        self.blobs.read(&avatar).await.map(Base64)
    }

    async fn read_known_versions(
        &self,
        tool_id: ToolId,
    ) -> Result<KnownVersions, ToolsRuntimeError> {
        if let Some(known) = self.known_versions_of(tool_id)? {
            return Ok(known);
        }
        let tool = self.tool_to_edit(tool_id).await?.tool;
        self.with_node(tool, async |node| {
            Ok(node.versions().known_versions().await?)
        })
        .await?
    }

    /// With the name and picture the person has in the app.
    pub async fn ask_to_be_author(&self, tool_id: ToolId) -> Result<(), ToolsRuntimeError> {
        let me = self.my_profile().await?;
        self.change_versions_of(tool_id, async |node| {
            node.versions().ask_to_be_author(me).await
        })
        .await
    }

    pub async fn accept_author(
        &self,
        tool_id: ToolId,
        request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let me = self.my_profile().await?;
        self.change_versions_of(tool_id, async |node| {
            node.versions().accept_author(request, me).await
        })
        .await
    }

    pub async fn decline_author(
        &self,
        tool_id: ToolId,
        request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        self.change_versions_of(tool_id, async |node| {
            node.versions().decline_author(request).await
        })
        .await
    }

    /// Also oneself, to stop being one.
    pub async fn remove_author(
        &self,
        tool_id: ToolId,
        author: Author,
    ) -> Result<(), ToolsRuntimeError> {
        self.change_versions_of(tool_id, async |node| {
            node.versions().remove_author(author).await
        })
        .await
    }

    async fn change_versions_of(
        &self,
        tool_id: ToolId,
        change: impl AsyncFnOnce(&ToolNode) -> Result<(), tool_node::ToolNodeError>,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.tool_to_edit(tool_id).await?.tool;
        self.change_versions(tool, change).await
    }

    pub(super) fn has_versions_to_merge(&self, tool_id: ToolId) -> bool {
        let known = self.known_versions.borrow();
        let known = known.get(&tool_id);
        known.is_some_and(|known| known.has_versions_to_merge)
    }

    /// Two authors published at once: the other's version, to put into one with the
    /// one this device runs.
    pub async fn versions_to_merge(
        &self,
        tool_id: ToolId,
    ) -> Result<(VersionHash, BundlesToMerge), ToolsRuntimeError> {
        let tool = self.tool_to_edit(tool_id).await?.tool;
        let to_merge = self.with_node(tool, async |node| {
            node.versions_to_merge(BUNDLE_TIMEOUT).await
        });
        Ok(to_merge.await??)
    }

    pub async fn publish_merge(
        &self,
        tool_id: ToolId,
        other: VersionHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        self.publish_and_run(tool_id, async |node| {
            node.versions().publish_merge(other, files).await
        })
        .await
    }

    /// This device runs what `publish` published from then on.
    pub(super) async fn publish_and_run(
        &self,
        tool_id: ToolId,
        publish: impl AsyncFnOnce(&ToolNode) -> Result<Arc<Tool>, tool_node::ToolNodeError>,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let running = self.tool_to_edit(tool_id).await?.tool;
        let newest = self.change_versions(running, publish).await?;
        let bundle_hash = newest.bundle().hash();
        self.set_installed_version(newest).await?;
        self.start_leading_invite_link_to_newest_version(tool_id);
        Ok(bundle_hash)
    }
}

#[cfg(test)]
mod tests;

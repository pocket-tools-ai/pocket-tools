//! A tool has one invite link at a time. Whoever has the tool invites with it, and
//! only its authors reset it: then the one before lets nobody else in.

use std::sync::Arc;

use tool::{Author, InviteCode, Tool, ToolId};
use tool_relay::{InviteLinks, InvitedTool, LinkedTool};

use super::{CheckedTool, PublishedCheck, ToolsRuntime, ToolsRuntimeError};
use crate::personal_space::PersonalOp;

#[derive(thiserror::Error, Debug)]
pub enum InviteLinksError {
    #[error("there is no relay to invite anyone through")]
    NoRelay,
    #[error("the relay did not answer about an invite link: {0}")]
    NotReached(anyhow::Error),
}

#[derive(Debug)]
pub enum OpenedInvite {
    ToJoin(CheckedTool),
    AlreadyInstalled(ToolId),
    /// An author reset the link, or it never was one.
    LeadsNowhere,
}

fn linked_tool(tool: &Tool, authors: Vec<Author>) -> LinkedTool {
    LinkedTool {
        network: tool.network_id(),
        made_by: tool.genesis().author,
        authors,
    }
}

impl ToolsRuntime {
    fn invite_links(&self) -> Result<&Arc<dyn InviteLinks>, InviteLinksError> {
        self.invite_links.as_ref().ok_or(InviteLinksError::NoRelay)
    }

    /// A link this device opened or invited with before opens the tool it has without asking the
    /// relay, also after it was reset: inside a tool people link to what is in it.
    pub async fn open_invite(&self, code: InviteCode) -> Result<OpenedInvite, ToolsRuntimeError> {
        if let Some(tool_id) = self.tool_known_by_invite_code(&code) {
            return Ok(OpenedInvite::AlreadyInstalled(tool_id));
        }
        let asked = self.invite_links()?.open_invite_link(&code).await;
        let Some(InvitedTool { author, bundle }) = asked.map_err(InviteLinksError::NotReached)?
        else {
            return Ok(OpenedInvite::LeadsNowhere);
        };
        let files = self.fetch_shared_bundle(bundle).await?;
        // Anyone who has the tool can make a link of their own to it, which its authors could
        // not reset.
        if files.author() != Some(author) {
            return Ok(OpenedInvite::LeadsNowhere);
        }
        Ok(match self.check_published(files).await? {
            PublishedCheck::Published(tool) => OpenedInvite::ToJoin(tool.invited_with(code)),
            PublishedCheck::AlreadyInstalled(tool_id) => {
                self.remember_invite_code(tool_id, code).await?;
                OpenedInvite::AlreadyInstalled(tool_id)
            }
        })
    }

    /// `None` for someone else's tool whose authors have invited nobody yet: it came in a file.
    pub async fn invite_code(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<InviteCode>, ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        let authors = self.authors_of(&tool)?;
        let published = if authors.contains(&self.me()?) {
            if let Err(error) = self.share_my_profile_in(tool_id).await {
                log::warn!("Whoever joins {tool_id} won't see who made it: {error}");
            }
            self.publish_invite_link(&tool, authors).await?
        } else {
            None
        };
        let code = match published {
            Some(code) => Some(code),
            // Not theirs to change, or the relay does not know yet that it is.
            None => {
                let asked = self
                    .invite_links()?
                    .invite_code_of(&tool.genesis().author, &tool.network_id())
                    .await;
                asked.map_err(InviteLinksError::NotReached)?
            }
        };
        if let Some(code) = code {
            self.remember_invite_code(tool_id, code).await?;
        }
        Ok(code)
    }

    /// Once it answers, the link before lets nobody else in.
    pub async fn reset_invite_link(
        &self,
        tool_id: ToolId,
    ) -> Result<InviteCode, ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        let authors = self.authors_of(&tool)?;
        if !authors.contains(&self.me()?) {
            return Err(ToolsRuntimeError::Refused(
                "only the tool's authors reset its invite link".to_string(),
            ));
        }
        let bundle = self.upload_installed_version(tool_id).await?;
        let linked = linked_tool(&tool, authors);
        let links = self.invite_links()?;
        let reset = links.reset_invite_link(&linked, &bundle).await;
        let code = reset.map_err(InviteLinksError::NotReached)?;
        let code = code.ok_or_else(|| {
            ToolsRuntimeError::Refused(
                "the relay has not heard yet that this device is one of the tool's authors"
                    .to_string(),
            )
        })?;
        self.remember_invite_code(tool_id, code).await?;
        Ok(code)
    }

    async fn publish_invite_link(
        &self,
        tool: &Tool,
        authors: Vec<Author>,
    ) -> Result<Option<InviteCode>, ToolsRuntimeError> {
        let bundle = self.upload_installed_version(tool.id()).await?;
        let linked = linked_tool(tool, authors);
        let links = self.invite_links()?;
        let published = links.publish_invite_link(&linked, &bundle).await;
        Ok(published.map_err(InviteLinksError::NotReached)?)
    }

    /// Whoever is invited from now on installs the version just published, and the relay hears who
    /// its authors are. If it fails they install the one before, and move to it as they open the
    /// tool.
    pub(super) fn start_leading_invite_link_to_newest_version(&self, tool_id: ToolId) {
        let has_invited = self
            .personal_space
            .contents()
            .borrow()
            .tools_by_invite_code
            .values()
            .any(|invited_to| *invited_to == tool_id);
        let known = self.known_versions.borrow().get(&tool_id).cloned();
        let has_other_authors = known.is_some_and(|known| known.authors.len() > 1);
        if !has_invited && !has_other_authors {
            return;
        }
        let tools = self.clone();
        tokio::spawn(async move {
            if let Err(error) = tools.invite_code(tool_id).await {
                log::warn!("The invite link of {tool_id} leads to an older version: {error}");
            }
        });
    }

    fn tool_known_by_invite_code(&self, code: &InviteCode) -> Option<ToolId> {
        let personal = self.personal_space.contents();
        let tool_id = personal.borrow().tools_by_invite_code.get(code).copied()?;
        self.find_tool_record(tool_id)
            .map(|record| record.tool_id())
    }

    pub(super) async fn remember_invite_code(
        &self,
        tool_id: ToolId,
        code: InviteCode,
    ) -> Result<(), ToolsRuntimeError> {
        if self.tool_known_by_invite_code(&code) == Some(tool_id) {
            return Ok(());
        }
        let known = PersonalOp::InviteCodeKnown { tool_id, code };
        Ok(self.personal_space.publish(known).await?)
    }
}

#[cfg(test)]
mod tests;

//! A tool has one invite link at a time. Whoever has the tool invites with it, and
//! only its author resets it: then the one before lets nobody else in.

use std::sync::Arc;

use tool::{InviteCode, ToolId};
use tool_relay::{InviteLinks, InvitedTool};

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
    /// Its author reset the link, or it never was one.
    LeadsNowhere,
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
        // Anyone who has the tool can make a link of their own to it, which its author could not
        // reset.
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

    /// `None` for someone else's tool whose author has invited nobody yet: it came in a file.
    pub async fn invite_code(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<InviteCode>, ToolsRuntimeError> {
        let tool = self.compiled_tool(tool_id).await?;
        let links = self.invite_links()?;
        let code = if self.is_author(&tool)? {
            let bundle = self.upload_installed_version(tool_id).await?;
            let published = links.publish_invite_link(&tool.network_id(), &bundle).await;
            Some(published.map_err(InviteLinksError::NotReached)?)
        } else {
            let asked = links
                .invite_code_of(&tool.genesis().author, &tool.network_id())
                .await;
            asked.map_err(InviteLinksError::NotReached)?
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
        if !self.is_author(&tool)? {
            return Err(ToolsRuntimeError::Refused(
                "only the tool's author resets its invite link".to_string(),
            ));
        }
        let bundle = self.upload_installed_version(tool_id).await?;
        let links = self.invite_links()?;
        let network_id = tool.network_id();
        let reset = links.reset_invite_link(&network_id, &bundle);
        let code = reset.await.map_err(InviteLinksError::NotReached)?;
        self.remember_invite_code(tool_id, code).await?;
        Ok(code)
    }

    /// Whoever is invited from now on installs the version just published. If it fails they
    /// install the one before, and move to it as they open the tool.
    pub(super) fn start_leading_invite_link_to_newest_version(&self, tool_id: ToolId) {
        let has_invited = self
            .personal_space
            .contents()
            .borrow()
            .tools_by_invite_code
            .values()
            .any(|invited_to| *invited_to == tool_id);
        if !has_invited {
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

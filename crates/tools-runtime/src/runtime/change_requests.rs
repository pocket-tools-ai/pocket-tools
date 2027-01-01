//! A tool's network hears of requests and answers only while it runs: while the
//! tool is open, or during a catch-up. What it said is kept in between.

use std::{collections::HashSet, sync::atomic::Ordering, time::Duration};

use futures::StreamExt;
use serde::Serialize;
use tool::{BundleHash, OpHash, ToolBundle, ToolId};
use tool_node::{
    ChangeRequestBundles, ChangeRequestInfo, ChangeRequestNews, KnownVersions, ToolNode,
};
use tool_store::{MAX_SUMMARY_CHARS, MAX_TITLE_CHARS, RequestState};

use super::{
    ToolEvent, ToolEventKind, ToolToEdit, ToolsRuntime, ToolsRuntimeError,
    versions::VERSIONS_TIMEOUT,
};
use crate::personal_space::PersonalOp;

/// For the relay to hand over what it holds.
const TIME_OPEN_PER_TOOL: Duration = Duration::from_secs(10);
const CATCHING_UP_AT_ONCE: usize = 3;
const BUNDLE_TIMEOUT: Duration = Duration::from_secs(30);

/// What whoever asks names a change request and says it does: both empty when
/// they could not tell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestWording {
    pub title: String,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MyChangeRequest {
    #[serde(flatten)]
    pub info: ChangeRequestInfo,
    /// Never of one still waiting.
    pub is_answer_seen: bool,
}

impl std::ops::Deref for MyChangeRequest {
    type Target = ChangeRequestInfo;

    fn deref(&self) -> &ChangeRequestInfo {
        &self.info
    }
}

impl ToolsRuntime {
    /// The first read of a tool's since the runtime started is what was known
    /// already: only what changes after it is news.
    pub(super) async fn refresh_known_versions(
        &self,
        node: &ToolNode,
    ) -> Result<(), tool_store::StoreError> {
        let known = node.versions().known_versions().await?;
        let tool_id = node.tool().id();
        let mut before = None;
        self.known_versions.send_if_modified(|all| {
            before = all.insert(tool_id, known.clone());
            before.as_ref() != Some(&known)
        });
        if let Some(before) = before {
            self.tell_change_request_news(tool_id, known.change_request_news_since(&before));
        }
        Ok(())
    }

    #[cfg(feature = "testing")]
    pub fn forget_known_versions(&self) {
        self.known_versions.send_replace(Default::default());
    }

    /// Not of an answer the person has seen, or put away, on another device.
    fn tell_change_request_news(&self, tool_id: ToolId, news: Vec<ChangeRequestNews>) {
        let looked_at = self.change_requests_looked_at(tool_id);
        for news in news {
            if let ChangeRequestNews::MineAnswered { hash, .. } = &news
                && looked_at.contains(hash)
            {
                continue;
            }
            let kind = ToolEventKind::ChangeRequestNews(news);
            let _ = self.tool_events.send(ToolEvent { tool_id, kind });
        }
    }

    fn change_requests_looked_at(&self, tool_id: ToolId) -> HashSet<OpHash> {
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        let seen = personal.seen_change_request_answers.get(&tool_id);
        let dismissed = personal.dismissed_change_requests.get(&tool_id);
        seen.into_iter()
            .chain(dismissed)
            .flatten()
            .copied()
            .collect()
    }

    /// Newest first.
    pub async fn change_requests_to_answer(
        &self,
        tool_id: ToolId,
    ) -> Result<Vec<ChangeRequestInfo>, ToolsRuntimeError> {
        Ok(match self.known_versions_of(tool_id)? {
            Some(known) => known.change_requests_to_answer(&self.blobs).await,
            None => Vec::new(),
        })
    }

    /// Newest first.
    pub async fn my_change_requests(
        &self,
        tool_id: ToolId,
    ) -> Result<Vec<MyChangeRequest>, ToolsRuntimeError> {
        let Some(known) = self.known_versions_of(tool_id)? else {
            return Ok(Vec::new());
        };
        let mine = known.my_change_requests(&self.blobs).await;
        let personal = self.personal_space.contents();
        let personal = personal.borrow();
        let dismissed = personal.dismissed_change_requests.get(&tool_id);
        let seen = personal.seen_change_request_answers.get(&tool_id);
        fn is_in(hashes: Option<&HashSet<OpHash>>, hash: &OpHash) -> bool {
            hashes.is_some_and(|hashes| hashes.contains(hash))
        }
        Ok(mine
            .into_iter()
            .filter(|request| !is_in(dismissed, &request.hash))
            .map(|info| MyChangeRequest {
                is_answer_seen: info.state != RequestState::Waiting && is_in(seen, &info.hash),
                info,
            })
            .collect())
    }

    /// Those still waiting, or not this device's, are left out.
    pub async fn mark_change_request_answers_seen(
        &self,
        tool_id: ToolId,
        change_requests: Vec<OpHash>,
    ) -> Result<(), ToolsRuntimeError> {
        let mine = self.my_change_requests(tool_id).await?;
        let answered_unseen: Vec<OpHash> = mine
            .iter()
            .filter(|request| request.state != RequestState::Waiting && !request.is_answer_seen)
            .map(|request| request.hash)
            .filter(|hash| change_requests.contains(hash))
            .collect();
        if answered_unseen.is_empty() {
            return Ok(());
        }
        let seen = PersonalOp::ChangeRequestAnswersSeen {
            tool_id,
            change_requests: answered_unseen,
        };
        self.personal_space.publish(seen).await?;
        Ok(())
    }

    /// Only one of this device's already answered: one waiting is withdrawn.
    pub async fn dismiss_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let mine = self.my_change_requests(tool_id).await?;
        let Some(request) = mine.iter().find(|request| request.hash == change_request) else {
            return Err(ToolsRuntimeError::Refused(
                "that is not a change this device asked for".to_string(),
            ));
        };
        if request.state == RequestState::Waiting {
            return Err(ToolsRuntimeError::Refused(
                "a change still waiting is withdrawn, not put away".to_string(),
            ));
        }
        let dismissed = PersonalOp::ChangeRequestDismissed {
            tool_id,
            change_request,
        };
        self.personal_space.publish(dismissed).await?;
        Ok(())
    }

    fn known_versions_of(
        &self,
        tool_id: ToolId,
    ) -> Result<Option<KnownVersions>, ToolsRuntimeError> {
        self.tool_record(tool_id)?;
        Ok(self.known_versions.borrow().get(&tool_id).cloned())
    }

    /// Does nothing while another catch-up runs.
    pub async fn fetch_change_requests_of_all_tools(&self) {
        if self.catching_up.swap(true, Ordering::SeqCst) {
            return;
        }
        futures::stream::iter(self.tool_records())
            .for_each_concurrent(CATCHING_UP_AT_ONCE, |record| async move {
                let tool_id = record.tool_id();
                let Ok(ToolToEdit { tool, problems }) = self.tool_to_edit(tool_id).await else {
                    return;
                };
                let held =
                    self.with_node(tool, async |_| tokio::time::sleep(TIME_OPEN_PER_TOOL).await);
                if let Err(error) = held.await {
                    log::warn!("Could not catch up on {tool_id}: {error}");
                }
                // Nobody can open it, which is when a tool moves to its author's newest version.
                if !problems.is_empty()
                    && let Err(error) = self.move_to_newest_version(tool_id).await
                {
                    log::warn!("{tool_id} is still broken: {error}");
                }
            })
            .await;
        self.catching_up.store(false, Ordering::SeqCst);
    }

    pub async fn change_request_bundles(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<ChangeRequestBundles, ToolsRuntimeError> {
        let tool = self.tool_to_edit(tool_id).await?.tool;
        let bundles = self.with_node(tool, async |node| {
            node.change_request_bundles(change_request, BUNDLE_TIMEOUT)
                .await
        });
        Ok(bundles.await??)
    }

    /// This device stays on the version it runs, which the request is made on. Each is apart
    /// from those asked for before.
    pub async fn create_change_request(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
        wording: RequestWording,
    ) -> Result<OpHash, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let running = self.tool_to_edit(tool_id).await?.tool;
        let made_on = running.bundle().hash();
        // What the model wrote may be longer than a request can say.
        let title: String = wording.title.chars().take(MAX_TITLE_CHARS).collect();
        let summary: String = wording.summary.chars().take(MAX_SUMMARY_CHARS).collect();
        let sending = self.with_node(running, async |node| {
            // On a tool only just installed it may still be on its way. If it
            // doesn't come, the request is refused for that.
            node.wait_until_author_published_bundle(made_on, VERSIONS_TIMEOUT)
                .await;
            let asking = node.versions().create_change_request(files, title, summary);
            let asked = asking.await?;
            // Sent already: whoever asked must not think it wasn't.
            if let Err(error) = self.refresh_known_versions(node).await {
                log::warn!(
                    "What is known of the versions of {tool_id} could not be read again: {error}"
                );
            }
            Ok::<_, tool_node::ToolNodeError>(asked)
        });
        Ok(sending.await??)
    }

    /// `files` are the request as the author tried and maybe changed it.
    pub async fn accept_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
        files: ToolBundle,
    ) -> Result<BundleHash, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let running = self.tool_to_edit(tool_id).await?.tool;
        let accepted = self
            .change_versions(running, async |node| {
                let versions = node.versions();
                versions.accept_change_request(change_request, files).await
            })
            .await?;
        let bundle_hash = accepted.bundle().hash();
        self.set_installed_version(accepted).await?;
        self.start_leading_invite_link_to_newest_version(tool_id);
        Ok(bundle_hash)
    }

    pub async fn withdraw_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.tool_to_edit(tool_id).await?.tool;
        self.change_versions(tool, async |node| {
            node.versions()
                .withdraw_change_request(change_request)
                .await
        })
        .await?;
        Ok(())
    }

    pub async fn decline_change_request(
        &self,
        tool_id: ToolId,
        change_request: OpHash,
    ) -> Result<(), ToolsRuntimeError> {
        let tool = self.tool_to_edit(tool_id).await?.tool;
        self.change_versions(tool, async |node| {
            node.versions().decline_change_request(change_request).await
        })
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

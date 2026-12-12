//! Editing a tool. Whoever has a tool can edit it, with the whole edited
//! bundle a coding agent hands back. The author's edit is the tool's newest
//! version, for everyone. Anyone else's goes to the author as a change
//! request, and runs nowhere, not even on their own device, until the
//! author accepts it and publishes it as a version.

use serde::Serialize;
use tool::{BundleHash, ToolBundle};
use tool_node::{ChangeRequest, MAX_UNPACKED_BYTES, NodeError, Op, SpaceMember, Topic, Version};

use super::{Tools, ToolsError, off_the_runtime, versions::next_version};
use crate::links::MAX_ZIP_BYTES;

/// What became of an edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditOutcome {
    /// The author's: it is the tool's newest version.
    Published { version: BundleHash },
    /// Anyone else's: it went to the author.
    #[serde(rename_all = "camelCase")]
    Requested { change_request: String },
}

/// Where this device stands with a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    /// This device made the tool.
    pub author: bool,
    /// Changes people asked for that no version took in, as far as this
    /// device has seen. Only counted for the author.
    pub open_change_requests: usize,
}

/// A change someone asked the author for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequestInfo {
    pub hash: String,
    pub author: String,
    pub summary: String,
    pub timestamp: u64,
    /// It says it changes the rules everyone shares.
    pub changes_rules: bool,
    /// Made on an older version than the newest: accepting it replaces
    /// whatever changed since.
    pub outdated: bool,
    /// Whether the author may accept it; see `acceptable`.
    pub acceptable: bool,
}

/// What the tool has in one topic on this device.
pub struct TopicData {
    pub topic: Topic,
    /// Every valid operation, oldest first by their authors' clocks.
    pub ops: Vec<Op>,
    /// Who is in it, if it is private and this device is.
    pub members: Vec<SpaceMember>,
}

/// An edit made on the newest version can always be accepted. One made on an
/// older version only if it keeps today's rules: otherwise accepting it
/// would quietly undo the rule changes made since.
fn acceptable(request: &ChangeRequest, newest: &Version) -> bool {
    request.based_on == newest.hash || request.rules == newest.rules
}

impl Tools {
    /// Edits the tool with these files. The author's edit is published as
    /// its newest version. Anyone else's goes to the author as a change
    /// request, `summary` telling what changed; this device stays on the
    /// version it runs.
    pub async fn edit(
        &self,
        tool_id: &str,
        files: ToolBundle,
        summary: &str,
    ) -> Result<EditOutcome, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let current = self.get(tool_id).await?;
        let (next, zip) = next_version(files, &current, record.bundle_hash).await?;
        if self.is_author(&current)? {
            let version = self.publish_next(record, &current, next, None).await?;
            return Ok(EditOutcome::Published { version });
        }
        let running = record.bundle_hash;
        let rules = next.rules_hash();
        let change_request = self
            .with_node(current, async |node| {
                let versions = node.store().versions()?;
                let based_on = versions
                    .iter()
                    .rev()
                    .find(|version| version.bundle == running)
                    .ok_or_else(|| {
                        ToolsError::Refused(
                            "the version this device runs has not arrived from the tool's author yet: try again in a moment"
                                .to_string(),
                        )
                    })?;
                // The author fetches it from the mailbox.
                let bundle_hash = self.sharing.share(zip).await?;
                let request =
                    node.publish_change_request(bundle_hash, rules, &based_on.hash, summary);
                Ok::<_, ToolsError>(request.await?)
            })
            .await??;
        Ok(EditOutcome::Requested { change_request })
    }

    /// Everything the tool has on this device, topic by topic, private ones
    /// too: what the tool editor works on a copy of. It never leaves the
    /// device.
    pub async fn data(&self, tool_id: &str) -> Result<Vec<TopicData>, ToolsError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let tool = self.get(tool_id).await?;
        let read = self.with_node(tool, async |node| {
            let mut data = Vec::new();
            for topic in node.store().topics()? {
                let logs = node.store().logs(&topic.id)?;
                let mut ops: Vec<Op> = logs.into_iter().flat_map(|log| log.ops).collect();
                // Stable, so each author's operations keep their order.
                ops.sort_by_key(|op| op.timestamp);
                let members = match node.members(&topic.id).await {
                    Ok(members) => members.borrow().clone(),
                    Err(_) => Vec::new(),
                };
                data.push(TopicData {
                    topic,
                    ops,
                    members,
                });
            }
            Ok::<_, NodeError>(data)
        });
        Ok(read.await??)
    }

    /// Where this device stands with the tool, as far as it has seen: what
    /// others publish arrives while the tool's network runs.
    pub async fn status(&self, tool_id: &str) -> Result<ToolStatus, ToolsError> {
        let _changing = self.changing.lock().await;
        let tool = self.get(tool_id).await?;
        if !self.is_author(&tool)? {
            return Ok(ToolStatus {
                author: false,
                open_change_requests: 0,
            });
        }
        let requests = self
            .with_node(tool, async |node| node.store().change_requests())
            .await??;
        Ok(ToolStatus {
            author: true,
            open_change_requests: requests.len(),
        })
    }

    /// The changes people asked for that no version took in, oldest first,
    /// for the tool's author.
    pub async fn change_requests(
        &self,
        tool_id: &str,
    ) -> Result<Vec<ChangeRequestInfo>, ToolsError> {
        let _changing = self.changing.lock().await;
        let tool = self.get(tool_id).await?;
        if !self.is_author(&tool)? {
            return Ok(Vec::new());
        }
        let (versions, requests) = self.versions_and_requests(tool_id).await?;
        let Some(newest) = versions.last() else {
            return Ok(Vec::new());
        };
        Ok(requests
            .into_iter()
            .map(|request| ChangeRequestInfo {
                changes_rules: request.rules != newest.rules,
                outdated: request.based_on != newest.hash,
                acceptable: acceptable(&request, newest),
                hash: request.hash,
                author: request.author,
                summary: request.summary,
                timestamp: request.timestamp,
            })
            .collect())
    }

    /// Takes a change request in, as the tool's author: its bundle becomes
    /// the tool's newest version, for everyone. Gives the version's hash.
    pub async fn accept_change_request(
        &self,
        tool_id: &str,
        change_request: &str,
    ) -> Result<BundleHash, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let current = self.get(tool_id).await?;
        if !self.is_author(&current)? {
            return Err(ToolsError::Refused(
                "only the tool's author accepts changes to it".to_string(),
            ));
        }
        let (versions, requests) = self.versions_and_requests(tool_id).await?;
        let request = requests
            .into_iter()
            .find(|request| request.hash == change_request)
            .ok_or_else(|| {
                ToolsError::Refused("that change is not waiting to be accepted".to_string())
            })?;
        let newest = versions
            .last()
            .ok_or_else(|| ToolsError::Refused("the tool has no versions yet".to_string()))?;
        if !acceptable(&request, newest) {
            return Err(ToolsError::Refused(
                "it was made on an older version, and the rules have changed since: it would undo that"
                    .to_string(),
            ));
        }
        let zip = self.sharing.fetch(&request.bundle).await?;
        if zip.len() as u64 > MAX_ZIP_BYTES {
            return Err(ToolsError::Refused(format!(
                "the change is larger than {MAX_ZIP_BYTES} bytes"
            )));
        }
        let files =
            off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?)).await?;
        // Whoever the zip came from, it must be the one the request names,
        // with the rules it says: that is what the author was told.
        if files.hash()? != request.bundle {
            return Err(ToolsError::Refused(
                "the zip that arrived is not the one the change names".to_string(),
            ));
        }
        let (next, _) = next_version(files, &current, record.bundle_hash).await?;
        if next.rules_hash() != request.rules {
            return Err(ToolsError::Refused(
                "its rules are not the ones it names".to_string(),
            ));
        }
        self.publish_next(record, &current, next, Some(&request.hash))
            .await
    }

    /// The tool's versions and open change requests, as this device has
    /// them. Whoever calls holds the tool's changes.
    async fn versions_and_requests(
        &self,
        tool_id: &str,
    ) -> Result<(Vec<Version>, Vec<ChangeRequest>), ToolsError> {
        let tool = self.get(tool_id).await?;
        self.with_node(tool, async |node| {
            Ok((node.store().versions()?, node.store().change_requests()?))
        })
        .await?
    }
}

#[cfg(test)]
mod tests;

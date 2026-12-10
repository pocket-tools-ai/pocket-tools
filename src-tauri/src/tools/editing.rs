//! Editing a tool. Whoever has a tool can edit it, with the whole edited
//! bundle a coding agent hands back. The author's edit is the tool's newest
//! version, for everyone. Anyone else's goes to the author as a change
//! request; if it only changes the look, it also runs on their own device
//! meanwhile, on the same data, until the author's next version replaces it.
//! An edit that changes the rules everyone shares waits for the author.

use serde::Serialize;
use tool::ToolBundle;
use tool_node::{
    ChangeRequest, MAX_UNPACKED_BYTES, NodeError, Op, SpaceMember, Topic, Update, Version,
};

use super::{
    Tools, ToolsError, off_the_runtime,
    versions::{hex, next_version},
};
use crate::links::MAX_ZIP_BYTES;

/// How long an edit waits for the version it was made on to arrive.
const VERSIONS_PATIENCE: std::time::Duration = std::time::Duration::from_secs(15);

/// What became of an edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditOutcome {
    /// The author's: it is the tool's newest version.
    Published { version: String },
    /// Anyone else's: it went to the author. `applied` if it runs on this
    /// device meanwhile, which only an edit of the look does.
    #[serde(rename_all = "camelCase")]
    Requested {
        change_request: String,
        applied: bool,
    },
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
    /// It runs this person's own edit of the look.
    pub local_edit: bool,
    /// The author's newest version was refused, so this one stays.
    pub update_refused: bool,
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
    /// Edits the tool with these files. `summary` tells the author what
    /// changed, when it is not the author who edits.
    pub async fn edit(
        &self,
        tool_id: &str,
        files: ToolBundle,
        summary: &str,
    ) -> Result<EditOutcome, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let current = self.get(tool_id).await?;
        let origin = current
            .origin()
            .ok_or_else(|| ToolsError::Refused("this tool is nobody's yet".to_string()))?;
        if origin.author == self.me()? {
            let version = self.publish_next(tool_id, files, None).await?;
            return Ok(EditOutcome::Published { version });
        }
        let (next, zip) = next_version(files, &current).await?;
        let bundle_hash = hex(blake3::hash(&zip));
        if bundle_hash == record.bundle_hash {
            return Err(ToolsError::Refused("nothing changed".to_string()));
        }
        // An edit of the look runs here meanwhile; one that changes the
        // rules everyone shares waits for the author.
        let applied = next.rules_hash() == current.rules_hash();
        // The author fetches it from the mailbox.
        self.sharing.share(zip.clone()).await?;
        let official = record
            .edited_from
            .clone()
            .unwrap_or_else(|| record.bundle_hash.clone());
        let rules = next.rules_hash().to_string();
        let change_request = self
            .with_node(current, async |node| {
                // Right after installing, the author's versions may still
                // be on their way.
                node.pins(&official, VERSIONS_PATIENCE).await;
                let versions = node.store().versions()?;
                let based_on = versions
                    .iter()
                    .rev()
                    .find(|version| version.bundle == official)
                    .ok_or_else(|| {
                        ToolsError::Refused(
                            "the tool's versions have not arrived yet: open the tool and try again"
                                .to_string(),
                        )
                    })?;
                let request =
                    node.publish_change_request(&bundle_hash, &rules, &based_on.hash, summary);
                Ok::<_, ToolsError>(request.await?)
            })
            .await??;
        if applied {
            self.blobs.put(&zip).await?;
            self.move_to(record, next, bundle_hash, Some(official))
                .await?;
        }
        Ok(EditOutcome::Requested {
            change_request,
            applied,
        })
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
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let tool = self.get(tool_id).await?;
        let author = tool.origin().map(|origin| origin.author.clone()) == Some(self.me()?);
        let official = record.edited_from.as_ref().unwrap_or(&record.bundle_hash);
        let (requests, update_refused) = self
            .with_node(tool, async |node| {
                let requests = node.store().change_requests()?;
                // Looks at the author's newest version as the open tool
                // would, which fetches it if this device does not run it.
                let update_refused = matches!(node.update(official).await?, Update::Refused(_));
                Ok::<_, ToolsError>((requests, update_refused))
            })
            .await??;
        Ok(ToolStatus {
            author,
            open_change_requests: if author { requests.len() } else { 0 },
            local_edit: record.edited_from.is_some(),
            update_refused,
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
        if tool.origin().map(|origin| origin.author.clone()) != Some(self.me()?) {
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
    ) -> Result<String, ToolsError> {
        let _changing = self.changing.lock().await;
        let current = self.get(tool_id).await?;
        if current.origin().map(|origin| origin.author.clone()) != Some(self.me()?) {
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
        let (next, _) = next_version(files.clone(), &current).await?;
        if next.rules_hash() != request.rules {
            return Err(ToolsError::Refused(
                "its rules are not the ones it names".to_string(),
            ));
        }
        self.publish_next(tool_id, files, Some(&request.hash)).await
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

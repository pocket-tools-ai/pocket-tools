//! Editing a tool. Whoever has a tool can edit it, with the whole edited
//! bundle a coding agent hands back. The author's edit is the tool's newest
//! version, for everyone. Anyone else's goes to the author as a change
//! request, and runs nowhere, not even on their own device, until the
//! author accepts it and publishes it as a version.

use serde::Serialize;

use tool::{BundleHash, ToolBundle};
use tool_node::{Member, Op, ToolNodeError, Topic};

use super::{Tools, ToolsError, versions::next_version};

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

/// What the tool has in one topic on this device.
pub struct TopicData {
    pub topic: Topic,
    /// Every valid operation, oldest first by their authors' clocks.
    pub ops: Vec<Op>,
    /// Who is in it, if it is private and this device is.
    pub members: Vec<Member>,
}

impl Tools {
    /// Edits the tool with these files. The author's edit is published as
    /// its newest version. Anyone else's goes to the author as a change
    /// request, which says nothing of what changed: the author's own side
    /// tells them. This device stays on the version it runs.
    pub async fn edit(&self, tool_id: &str, files: ToolBundle) -> Result<EditOutcome, ToolsError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let current = self.get(tool_id).await?;
        let next = next_version(files, &current, record.bundle_hash).await?;
        if self.is_author(&current)? {
            let version = self.publish_next(record, &current, next, None).await?;
            return Ok(EditOutcome::Published { version });
        }
        let running = record.bundle_hash;
        let rules = next.rules_hash();
        let change_request = self
            .with_node(current, async |node| {
                let versions = node.versions().list_versions()?;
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
                // Kept until the request names it, which takes it to the author.
                let (bundle_hash, _kept) = self.blobs.put_bundle(next.bundle()).await?;
                let request =
                    node.versions()
                        .request_change(bundle_hash, rules, &based_on.hash);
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
            for topic in node.list_topics()? {
                let (logs, members) = match node.open_space(&topic.id).await {
                    Ok(space) => (space.logs()?, space.members().borrow().clone()),
                    Err(_) => (node.open_topic(&topic.id).await?.logs()?, Vec::new()),
                };
                let mut ops: Vec<Op> = logs.into_iter().flat_map(|log| log.ops).collect();
                // Stable, so each author's operations keep their order.
                ops.sort_by_key(|op| op.timestamp);
                data.push(TopicData {
                    topic,
                    ops,
                    members,
                });
            }
            Ok::<_, ToolNodeError>(data)
        });
        Ok(read.await??)
    }
}

#[cfg(test)]
mod tests;

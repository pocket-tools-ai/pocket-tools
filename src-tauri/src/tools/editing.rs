//! Editing a tool. Whoever has a tool can edit it, with the whole edited
//! bundle a coding agent hands back. The author's edit is the tool's newest
//! version, for everyone. Anyone else's goes to the author as a change
//! request, and runs nowhere, not even on their own device, until the
//! author accepts it and publishes it as a version.

use serde::Serialize;

use tool::{BundleHash, NetworkId, OpHash, ToolBundle};
use tool_node::{Member, ToolNodeError, TopicId};
use tool_store::{Database, Topic};

use super::{Tools, ToolsError, versions::next_version};

/// What became of an edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditOutcome {
    /// The author's: it is the tool's newest version.
    Published { version: BundleHash },
    /// Anyone else's: it went to the author.
    #[serde(rename_all = "camelCase")]
    Requested { change_request: OpHash },
}

/// What the tool has on this device, copied.
pub struct DataCopy {
    /// Everything its store holds, in memory.
    pub store: Database,
    /// Each of its private topics with who is in it, as far as this device
    /// knows: nobody, where it is not in it itself.
    pub members: Vec<(TopicId, Vec<Member>)>,
}

impl Tools {
    /// Edits the tool with these files. The author's edit is published as
    /// its newest version. Anyone else's goes to the author as a change
    /// request, which says nothing of what changed: the author's own side
    /// tells them. This device stays on the version it runs.
    pub async fn edit(
        &self,
        tool_id: NetworkId,
        files: ToolBundle,
    ) -> Result<EditOutcome, ToolsError> {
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
                let request = node
                    .versions()
                    .request_change(bundle_hash, rules, based_on.hash)
                    .await?;
                self.hear_versions(node).await?;
                Ok::<_, ToolsError>(request)
            })
            .await??;
        Ok(EditOutcome::Requested { change_request })
    }

    /// Everything the tool has on this device, private topics too: what the
    /// tool editor works on a copy of. It never leaves the device.
    pub async fn data(&self, tool_id: NetworkId) -> Result<DataCopy, ToolsError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let tool = self.get(tool_id).await?;
        let read = self.with_node(tool, async |node| {
            let mut members = Vec::new();
            for topic in node.list_topics()? {
                let Topic::Space { id, .. } = topic else {
                    continue;
                };
                let in_it = match node.open_space(&id) {
                    Ok(space) => space.members().borrow().clone(),
                    Err(_) => Vec::new(),
                };
                members.push((id, in_it));
            }
            let store = node.store_copy()?;
            Ok::<_, ToolNodeError>(DataCopy { store, members })
        });
        Ok(read.await??)
    }
}

#[cfg(test)]
mod tests;

//! Editing one of the tools, which its node does, and what the editor works
//! on a copy of.

use tool::{NetworkId, ToolBundle};
use tool_node::{EditOutcome, Member, ToolNodeError, TopicId};
use tool_store::{Database, Topic};

use super::{ToolsRuntime, ToolsRuntimeError};

/// What the tool has on this device, copied.
pub struct DataCopy {
    /// Everything its store holds, in memory.
    pub store: Database,
    /// Each of its private topics with who is in it, as far as this device
    /// knows: nobody, where it is not in it itself.
    pub members: Vec<(TopicId, Vec<Member>)>,
}

impl ToolsRuntime {
    /// Edits the tool with these files. The author's edit is its newest
    /// version, and this device moves to it. Anyone else's goes to the author
    /// as a change request, and this device stays on the version it runs.
    pub async fn edit(
        &self,
        tool_id: NetworkId,
        files: ToolBundle,
    ) -> Result<EditOutcome, ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let running = self.get(tool_id).await?;
        let outcome = self
            .with_node(running, async |node| {
                let outcome = node.versions().edit(files).await?;
                self.refresh_known_versions(node).await?;
                Ok::<_, ToolsRuntimeError>(outcome)
            })
            .await??;
        if let EditOutcome::Published(newest) = &outcome {
            self.move_to(record, newest.clone(), newest.bundle().hash())
                .await?;
        }
        Ok(outcome)
    }

    /// Everything the tool has on this device, private topics too: what the
    /// tool editor works on a copy of. It never leaves the device.
    pub async fn data(&self, tool_id: NetworkId) -> Result<DataCopy, ToolsRuntimeError> {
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

//! Publishing a new version of one of the tools or asking its author for a
//! change, which its node does, and what the editor works on a copy of.

use tool::{OpHash, ToolBundle, ToolId};
use tool_node::{Member, ToolNodeError, TopicId};
use tool_store::{Database, Topic};

use super::{ToolsRuntime, ToolsRuntimeError, versions::VERSIONS_TIMEOUT};

/// What the tool has on this device, copied.
pub struct DataCopy {
    /// Everything its store holds, in memory.
    pub store: Database,
    /// Each of its private topics with who is in it, as far as this device
    /// knows: nobody, where it is not in it itself.
    pub members: Vec<(TopicId, Vec<Member>)>,
}

impl ToolsRuntime {
    /// Publishes these files as the tool's newest version, as its author, and
    /// moves to it.
    pub async fn publish_new_version(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
    ) -> Result<(), ToolsRuntimeError> {
        let _changing = self.changing.lock().await;
        let record = self.tool_record(tool_id)?;
        let running = self.compiled_tool(tool_id).await?;
        let newest = self
            .with_node(running, async |node| {
                let newest = node.versions().publish_new_version(files).await?;
                self.refresh_known_versions(node).await?;
                Ok::<_, ToolsRuntimeError>(newest)
            })
            .await??;
        let bundle_hash = newest.bundle().hash();
        self.move_to(record, newest, bundle_hash).await?;
        Ok(())
    }

    /// Asks the tool's author for these files as its newest version, as anyone
    /// but them. This device stays on the version it runs.
    pub async fn create_change_request(
        &self,
        tool_id: ToolId,
        files: ToolBundle,
    ) -> Result<OpHash, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let running = self.compiled_tool(tool_id).await?;
        self.with_node(running, async |node| {
            // On a tool only just installed it may still be on its way. If it
            // doesn't come, the request is refused for that.
            let running = node.tool().bundle().hash();
            node.wait_until_author_published_bundle(running, VERSIONS_TIMEOUT)
                .await;
            let change_request = node.versions().create_change_request(files).await?;
            self.refresh_known_versions(node).await?;
            Ok::<_, ToolsRuntimeError>(change_request)
        })
        .await?
    }

    /// Everything the tool has on this device, private topics too: what the
    /// tool editor works on a copy of. It never leaves the device.
    pub async fn copy_tool_data(&self, tool_id: ToolId) -> Result<DataCopy, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let tool = self.compiled_tool(tool_id).await?;
        let read = self.with_node(tool, async |node| {
            let mut members = Vec::new();
            for topic in node.list_topics()? {
                let Topic::Space { id, .. } = topic else {
                    continue;
                };
                let in_it = match node.get_synced_private_topic(&id) {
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

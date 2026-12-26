use tool::ToolId;
use tool_node::{Member, ToolNodeError, TopicId};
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

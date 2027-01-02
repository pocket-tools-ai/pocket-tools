use tool::ToolId;
use tool_node::{Member, ToolNodeError, TopicId};
use tool_store::{Database, Topic};

use super::{ToolsRuntime, ToolsRuntimeError};

pub struct DataCopy {
    pub store: Database,
    pub groups: Vec<GroupCopy>,
}

pub struct GroupCopy {
    pub id: TopicId,
    pub is_private: bool,
    /// Nobody where this device is not in a private one, or none has arrived.
    pub members: Vec<Member>,
}

impl ToolsRuntime {
    /// Private groups too: it must never leave the device.
    pub async fn copy_tool_data(&self, tool_id: ToolId) -> Result<DataCopy, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let tool = self.tool_to_edit(tool_id).await?.tool;
        let read = self.with_node(tool, async |node| {
            let mut groups = Vec::new();
            for topic in node.list_topics()? {
                let Topic::Group { id, .. } = topic else {
                    continue;
                };
                let Ok(group) = node.get_open_topic(&id) else {
                    continue;
                };
                groups.push(GroupCopy {
                    id,
                    is_private: group.is_private_if_known().unwrap_or(true),
                    members: group.members()?.borrow().clone(),
                });
            }
            let store = node.store_copy()?;
            Ok::<_, ToolNodeError>(DataCopy { store, groups })
        });
        Ok(read.await??)
    }
}

use tool::ToolId;
use tool_node::{Member, ToolNodeError, TopicId};
use tool_store::{Database, Topic};

use super::{ToolsRuntime, ToolsRuntimeError};

pub struct DataCopy {
    pub store: Database,
    /// No members where this device is not in the topic.
    pub members: Vec<(TopicId, Vec<Member>)>,
}

impl ToolsRuntime {
    /// Private topics too: it must never leave the device.
    pub async fn copy_tool_data(&self, tool_id: ToolId) -> Result<DataCopy, ToolsRuntimeError> {
        // Not while the tool is removed or moves to another version.
        let _changing = self.changing.lock().await;
        let tool = self.tool_to_edit(tool_id).await?.tool;
        let read = self.with_node(tool, async |node| {
            let mut members = Vec::new();
            for topic in node.list_topics()? {
                let Topic::Private { id, .. } = topic else {
                    continue;
                };
                let in_it = node.get_open_topic(&id).and_then(|topic| topic.members());
                let in_it = in_it.map_or_else(|_| Vec::new(), |members| members.borrow().clone());
                members.push((id, in_it));
            }
            let store = node.store_copy()?;
            Ok::<_, ToolNodeError>(DataCopy { store, members })
        });
        Ok(read.await??)
    }
}

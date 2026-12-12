//! What the tool editor works on: everything a tool has on this device, and
//! whether this device may publish its versions. Only the tool's author
//! edits it; anyone else clones it to have one of their own.

use serde::Serialize;
use tool_node::{NodeError, Op, SpaceMember, Topic};

use super::{Tools, ToolsError};

/// Where this device stands with a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    /// This device made the tool.
    pub author: bool,
}

/// What the tool has in one topic on this device.
pub struct TopicData {
    pub topic: Topic,
    /// Every valid operation, oldest first by their authors' clocks.
    pub ops: Vec<Op>,
    /// Who is in it, if it is private and this device is.
    pub members: Vec<SpaceMember>,
}

impl Tools {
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

    /// Where this device stands with the tool.
    pub async fn status(&self, tool_id: &str) -> Result<ToolStatus, ToolsError> {
        let tool = self.get(tool_id).await?;
        Ok(ToolStatus {
            author: self.is_author(&tool)?,
        })
    }
}

#[cfg(test)]
mod tests;

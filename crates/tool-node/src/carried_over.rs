//! What a clone is offered of the tool it was cloned from: the operations
//! of the original's public topics, as the device that cloned it had them
//! then. They are not the clone's data: its own tool decides what to write
//! again, signed anew and judged by its own rules.

use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use crate::{NodeError, Op, ToolStore};

const FILE: &str = "carried-over.json";

/// How many operations a clone is offered at most: the oldest ones.
pub const MAX_CARRIED_OVER: usize = 20_000;

/// An operation of the original, and the topic it was written in there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CarriedOver {
    pub topic: CarriedTopic,
    pub op: Op,
}

/// A topic as a tool names it: its type, and its key within the type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarriedTopic {
    #[serde(rename = "type")]
    pub topic_type: String,
    pub key: String,
}

impl ToolStore {
    /// Every valid operation of the tool's public topics on this device,
    /// oldest first by their authors' clocks. What was written in private
    /// stays where it was.
    pub fn public_data(&self) -> Result<Vec<CarriedOver>, NodeError> {
        let mut data = Vec::new();
        for topic in self.topics()? {
            // Only what is known to be public: a type this bundle can't
            // place is left where it was.
            if self.tool().is_private(&topic.topic_type) != Some(false) {
                continue;
            }
            let carried = CarriedTopic {
                topic_type: topic.topic_type,
                key: topic.key,
            };
            for log in self.logs(&topic.id)? {
                data.extend(log.ops.into_iter().map(|op| CarriedOver {
                    topic: carried.clone(),
                    op,
                }));
            }
        }
        data.sort_by(|a, b| (a.op.timestamp, &a.op.hash).cmp(&(b.op.timestamp, &b.op.hash)));
        data.truncate(MAX_CARRIED_OVER);
        Ok(data)
    }
}

/// Keeps what a clone is offered, next to its own data in `dir`.
pub fn keep(dir: &Path, data: &[CarriedOver]) -> io::Result<()> {
    std::fs::write(dir.join(FILE), serde_json::to_vec(data)?)
}

/// What the tool whose data lives in `dir` is offered: nothing, unless it is
/// a clone that was handed something.
pub fn read(dir: &Path) -> io::Result<Vec<CarriedOver>> {
    match std::fs::read(dir.join(FILE)) {
        Ok(kept) => Ok(serde_json::from_slice(&kept)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

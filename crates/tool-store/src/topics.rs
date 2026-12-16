//! The tool's own topics this device is subscribed to: the ones its rules
//! name.

use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tool::{Tool, TopicId, UnknownOpType};

use crate::{
    StoreError,
    database::{DatabaseError, SharedDatabase, hex_column},
};

pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS topics (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    topic TEXT NOT NULL UNIQUE,
    topic_type TEXT NOT NULL,
    key TEXT NOT NULL
);
";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    pub id: TopicId,
    pub topic_type: String,
    /// What the tool named this topic within its type; empty for the one
    /// topic of that type the whole tool shares.
    pub key: String,
}

/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct Topics {
    tool: Arc<Tool>,
    database: SharedDatabase,
}

impl Topics {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Self {
        Topics { tool, database }
    }

    /// The topic of this type with this key, the same one on every device
    /// that has the tool, which this device then subscribes to.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, StoreError> {
        if self.is_private(topic_type)? {
            return Err(StoreError::PrivateTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: self.tool.topic_id(topic_type, key)?,
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        })
    }

    /// The private topic of this type that p2panda knows as `topic_id`,
    /// which this device then subscribes to.
    pub fn space(&self, topic_type: &str, topic_id: TopicId) -> Result<Topic, StoreError> {
        if !self.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: topic_id,
            topic_type: topic_type.to_string(),
            key: String::new(),
        })
    }

    /// Whether topics of this type are private, by today's rules: a type
    /// they don't have is unknown, whatever earlier rules said.
    pub fn is_private(&self, topic_type: &str) -> Result<bool, StoreError> {
        self.tool
            .is_private(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()).into())
    }

    fn subscribe(&self, topic: Topic) -> Result<Topic, StoreError> {
        self.database.lock().connection.execute(
            "INSERT OR IGNORE INTO topics (topic, topic_type, key) VALUES (?1, ?2, ?3)",
            params![topic.id.to_string(), topic.topic_type, topic.key],
        )?;
        Ok(topic)
    }

    /// Nothing for a topic this device is not subscribed to.
    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, StoreError> {
        Ok(topic_type(&self.database.lock().connection, topic)?)
    }

    /// As they are now, in the order they were first opened: those of a
    /// type today's rules have. One of a type they dropped can't be opened
    /// any more, so it is not one of the tool's.
    pub fn subscribed(&self) -> Result<Vec<Topic>, StoreError> {
        let database = self.database.lock();
        let mut query = database
            .connection
            .prepare_cached("SELECT topic, topic_type, key FROM topics ORDER BY position")?;
        let topics = query
            .query_map([], |row| {
                Ok(Topic {
                    id: hex_column(row, 0)?,
                    topic_type: row.get(1)?,
                    key: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<Topic>, _>>()?;
        Ok(topics
            .into_iter()
            .filter(|topic| {
                self.tool
                    .topic_types
                    .contains_key(topic.topic_type.as_str())
            })
            .collect())
    }
}

pub(crate) fn topic_type(
    connection: &Connection,
    topic: &TopicId,
) -> Result<Option<String>, DatabaseError> {
    Ok(connection
        .prepare_cached("SELECT topic_type FROM topics WHERE topic = ?1")?
        .query_row([topic.to_string()], |row| row.get(0))
        .optional()?)
}

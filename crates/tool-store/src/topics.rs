//! The tool's own topics this device is subscribed to: the ones its rules
//! name.

use std::{path::Path, sync::Arc};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use tool::{Tool, TopicId, UnknownOpType};

use crate::{
    StoreError,
    database::{SharedDatabase, hex_column},
};

// A topic's key is null for a space: p2panda names a space, not the tool.
pub(crate) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS topics (
    position INTEGER PRIMARY KEY AUTOINCREMENT,
    topic TEXT NOT NULL UNIQUE,
    topic_type TEXT NOT NULL,
    key TEXT
);
";

/// Whether a topic is private is a fact of the topic, settled when this
/// device subscribed to it: rules that later make its type private, or no
/// longer, do not turn one kind into the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Topic {
    // Tools read this kind as `open`.
    /// Its id is worked out from its type and key, the same on every
    /// device.
    #[serde(rename = "open")]
    Public {
        id: TopicId,
        topic_type: String,
        /// What the tool named this topic within its type; empty for the
        /// one topic of that type the whole tool shares.
        key: String,
    },
    /// A private topic: p2panda's space, which gives it its id.
    Space { id: TopicId, topic_type: String },
}

impl Topic {
    pub fn id(&self) -> TopicId {
        match self {
            Topic::Public { id, .. } | Topic::Space { id, .. } => *id,
        }
    }

    pub fn topic_type(&self) -> &str {
        match self {
            Topic::Public { topic_type, .. } | Topic::Space { topic_type, .. } => topic_type,
        }
    }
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
    pub fn subscribe_to_public_topic(
        &self,
        topic_type: &str,
        key: &str,
    ) -> Result<Topic, StoreError> {
        if self.is_private(topic_type)? {
            return Err(StoreError::PrivateTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic::Public {
            id: self.tool.topic_id(topic_type, key)?,
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        })
    }

    /// The private topic of this type that p2panda knows as `topic_id`,
    /// which this device then subscribes to.
    pub fn subscribe_to_private_topic(
        &self,
        topic_type: &str,
        topic_id: TopicId,
    ) -> Result<Topic, StoreError> {
        if !self.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic::Space {
            id: topic_id,
            topic_type: topic_type.to_string(),
        })
    }

    /// Whether new topics of this type are private, by today's rules: a
    /// type they don't have is unknown, whatever earlier rules said.
    pub fn is_private(&self, topic_type: &str) -> Result<bool, StoreError> {
        self.tool
            .is_private(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()).into())
    }

    fn subscribe(&self, topic: Topic) -> Result<Topic, StoreError> {
        let key = match &topic {
            Topic::Public { key, .. } => Some(key.as_str()),
            Topic::Space { .. } => None,
        };
        self.database.lock().connection.execute(
            "INSERT OR IGNORE INTO topics (topic, topic_type, key) VALUES (?1, ?2, ?3)",
            params![topic.id().to_string(), topic.topic_type(), key],
        )?;
        Ok(topic)
    }

    /// What this device has of the topic stays, and nothing more of it is
    /// taken in.
    pub fn unsubscribe(&self, topic: &TopicId) -> Result<(), StoreError> {
        self.database.lock().connection.execute(
            "DELETE FROM topics WHERE topic = ?1",
            params![topic.to_string()],
        )?;
        Ok(())
    }

    /// Nothing for a topic this device is not subscribed to.
    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, StoreError> {
        Ok(topic_type(&self.database.lock().connection, topic)?)
    }

    /// As they are now, in the order they were first opened: those of a
    /// type today's rules have. One of a type they dropped can't be written
    /// in any more, so it is not one of the tool's.
    pub fn subscribed(&self) -> Result<Vec<Topic>, StoreError> {
        let database = self.database.lock();
        let mut query = database
            .connection
            .prepare_cached("SELECT topic, topic_type, key FROM topics ORDER BY position")?;
        let topics = query
            .query_map([], |row| {
                let id = hex_column(row, 0)?;
                let topic_type = row.get(1)?;
                Ok(match row.get::<_, Option<String>>(2)? {
                    Some(key) => Topic::Public {
                        id,
                        topic_type,
                        key,
                    },
                    None => Topic::Space { id, topic_type },
                })
            })?
            .collect::<Result<Vec<Topic>, _>>()?;
        Ok(topics
            .into_iter()
            .filter(|topic| self.tool.topic_types.contains_key(topic.topic_type()))
            .collect())
    }
}

pub(crate) fn topic_type(
    connection: &Connection,
    topic: &TopicId,
) -> rusqlite::Result<Option<String>> {
    Ok(connection
        .prepare_cached("SELECT topic_type FROM topics WHERE topic = ?1")?
        .query_row([topic.to_string()], |row| row.get(0))
        .optional()?)
}

/// Every topic subscribed to in the tool's database at `path`, read apart
/// from its store, so a tool that isn't open needn't be: none before the
/// tool first opened.
pub fn subscribed_ids_in(path: &Path) -> Result<Vec<TopicId>, StoreError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut query = connection.prepare("SELECT topic FROM topics ORDER BY position")?;
    let ids = query.query_map([], |row| hex_column(row, 0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

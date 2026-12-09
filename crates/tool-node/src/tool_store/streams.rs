use std::collections::HashMap;

use futures_core::Stream;
use tool::TopicId;

use super::{Log, ToolStore};
use crate::{Database, NodeError, Status, Topic};

impl ToolStore {
    /// Resolves once the operation is known and has been accepted or refused.
    pub async fn wait_until_final(&self, hash: &str) {
        let mut writes = self.writes.subscribe();
        loop {
            let status = self
                .database()
                .op(hash)
                .ok()
                .flatten()
                .map(|stored| stored.status);
            if status.is_some_and(Status::is_final) || writes.changed().await.is_err() {
                return;
            }
        }
    }

    /// The author's versions, sent whole each time one arrives.
    pub fn watch_versions(
        &self,
    ) -> impl Stream<Item = Result<Vec<crate::Version>, NodeError>> + Send + use<> {
        let tool = self.tool.clone();
        replaced_on_write(self.clone(), move |database| {
            Ok(crate::versions::read(database, &tool)?)
        })
    }

    /// The tool's topics, sent whole each time the list changes.
    pub fn watch_topics(&self) -> impl Stream<Item = Result<Vec<Topic>, NodeError>> + Send + use<> {
        replaced_on_write(self.clone(), |database| {
            let mut topics = database.topics()?;
            topics.retain(|topic| topic.topic_type != tool::VERSIONS_TOPIC_TYPE);
            Ok(topics)
        })
    }

    /// Every author's log in the topic: all of them first, then only what
    /// each author added since the previous item.
    pub fn watch_logs(
        &self,
        topic: &TopicId,
    ) -> impl Stream<Item = Result<Vec<Log>, NodeError>> + Send + use<> {
        let store = self.clone();
        let topic = *topic;
        // Subscribed before the first read, so a write in between is not missed.
        let mut writes = store.writes.subscribe();
        async_stream::stream! {
            let mut next_seqs = HashMap::new();
            let mut sent_snapshot = false;
            loop {
                match store.logs_since(&topic, &mut next_seqs) {
                    Err(error) => {
                        yield Err(error);
                        break;
                    }
                    Ok(added) => {
                        if !added.is_empty() || !sent_snapshot {
                            sent_snapshot = true;
                            yield Ok(added);
                        }
                    }
                }
                if writes.changed().await.is_err() {
                    break;
                }
            }
        }
    }
}

/// For short values with no position to resume from: reads again after every
/// write and yields when the answer differs. Ends after an error.
fn replaced_on_write<T>(
    store: ToolStore,
    read: impl Fn(&Database) -> Result<T, NodeError> + Send + 'static,
) -> impl Stream<Item = Result<T, NodeError>> + Send
where
    T: PartialEq + Clone + Send + 'static,
{
    let mut writes = store.writes.subscribe();
    async_stream::stream! {
        let mut last_sent: Option<T> = None;
        loop {
            // Read on its own, so the database is not held across a yield.
            let read_now = read(&store.database());
            match read_now {
                Err(error) => {
                    yield Err(error);
                    break;
                }
                Ok(current) => {
                    if last_sent.as_ref() != Some(&current) {
                        last_sent = Some(current.clone());
                        yield Ok(current);
                    }
                }
            }
            if writes.changed().await.is_err() {
                break;
            }
        }
    }
}

use futures_core::Stream;
use tool::TopicId;

use super::ToolStore;
use crate::{Database, DatabaseError, Op, Status, Topic};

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

    /// The tool's topics, sent whole each time the list changes.
    pub fn watch_topics(&self) -> impl Stream<Item = Vec<Topic>> + Send + use<> {
        replaced_on_write(self.clone(), move |database| database.topics())
    }

    /// Who has published in the topic, sent whole each time the list changes.
    pub fn authors(&self, topic: &TopicId) -> impl Stream<Item = Vec<String>> + Send + use<> {
        let topic = *topic;
        replaced_on_write(self.clone(), move |database| database.authors(&topic))
    }

    /// One author's valid operations in a topic: first everything there is,
    /// then only what was added since the previous item.
    pub fn log(&self, topic: &TopicId, author: &str) -> impl Stream<Item = Vec<Op>> + Send + use<> {
        let data = self.clone();
        let (topic, author) = (*topic, author.to_string());
        // Subscribed before the first read, so a write in between is not missed.
        let mut writes = data.writes.subscribe();
        async_stream::stream! {
            let mut next_seq = 0;
            let mut sent_snapshot = false;
            loop {
                let added = data
                    .database()
                    .log_from(&topic, &author, next_seq)
                    .unwrap_or_default();
                if let Some((newest_seq, _)) = added.last() {
                    next_seq = newest_seq + 1;
                }
                if !added.is_empty() || !sent_snapshot {
                    sent_snapshot = true;
                    yield added.into_iter().map(|(_, op)| op).collect();
                }
                if writes.changed().await.is_err() {
                    break;
                }
            }
        }
    }
}

/// For short values with no position to resume from: reads again after every
/// write and yields when the answer differs.
fn replaced_on_write<T>(
    data: ToolStore,
    read: impl Fn(&Database) -> Result<T, DatabaseError> + Send + 'static,
) -> impl Stream<Item = T> + Send
where
    T: PartialEq + Clone + Default + Send + 'static,
{
    let mut writes = data.writes.subscribe();
    async_stream::stream! {
        let mut last_sent: Option<T> = None;
        loop {
            let current = read(&data.database()).unwrap_or_default();
            if last_sent.as_ref() != Some(&current) {
                last_sent = Some(current.clone());
                yield current;
            }
            if writes.changed().await.is_err() {
                break;
            }
        }
    }
}

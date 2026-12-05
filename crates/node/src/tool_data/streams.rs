use std::sync::Arc;

use futures_core::Stream;

use super::ToolData;
use crate::{Op, Status, Store, StoreError, Topic, node::Shared};

impl ToolData {
    /// Resolves once the operation is known and has been accepted or refused.
    pub async fn wait_until_final(&self, hash: &str) {
        let mut writes = self.shared.writes.subscribe();
        loop {
            let status = self
                .shared
                .store()
                .op(&self.network, hash)
                .ok()
                .flatten()
                .map(|stored| stored.status);
            if status.is_some_and(Status::is_final) || writes.changed().await.is_err() {
                return;
            }
        }
    }

    /// The tool's topics, sent whole each time the list changes.
    pub fn topics(&self) -> impl Stream<Item = Vec<Topic>> + Send + use<> {
        let network = self.network.clone();
        replaced_on_write(self.shared.clone(), move |store| store.topics(&network))
    }

    /// Who has published in the topic, sent whole each time the list changes.
    pub fn authors(&self, topic: &str) -> impl Stream<Item = Vec<String>> + Send + use<> {
        let (network, topic) = (self.network.clone(), topic.to_string());
        replaced_on_write(self.shared.clone(), move |store| {
            store.authors(&network, &topic)
        })
    }

    /// One author's valid operations in a topic: first everything there is,
    /// then only what was added since the previous item.
    pub fn log(&self, topic: &str, author: &str) -> impl Stream<Item = Vec<Op>> + Send + use<> {
        let shared = self.shared.clone();
        let (network, topic, author) =
            (self.network.clone(), topic.to_string(), author.to_string());
        // Subscribed before the first read, so a write in between is not missed.
        let mut writes = shared.writes.subscribe();
        async_stream::stream! {
            let mut next_seq = 0;
            let mut sent_snapshot = false;
            loop {
                let added = shared
                    .store()
                    .log_from(&network, &topic, &author, next_seq)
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
    shared: Arc<Shared>,
    read: impl Fn(&Store) -> Result<T, StoreError> + Send + 'static,
) -> impl Stream<Item = T> + Send
where
    T: PartialEq + Clone + Default + Send + 'static,
{
    let mut writes = shared.writes.subscribe();
    async_stream::stream! {
        let mut last_sent: Option<T> = None;
        loop {
            let current = read(&shared.store()).unwrap_or_default();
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

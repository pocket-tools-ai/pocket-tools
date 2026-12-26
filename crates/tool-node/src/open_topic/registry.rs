use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex, MutexGuard},
};

use tokio::sync::{OnceCell, watch};
use tool::TopicId;

use super::OpenTopic;
use crate::ToolNodeError;

type OpeningTopic = Arc<OnceCell<Arc<OpenTopic>>>;

/// Each topic opens once, however many ask for it at the same time, and
/// opening one keeps nobody from the others.
#[derive(Default)]
pub(crate) struct OpenTopics {
    by_id: Mutex<HashMap<TopicId, OpeningTopic>>,
    open_ids: watch::Sender<BTreeSet<TopicId>>,
}

impl OpenTopics {
    fn by_id(&self) -> MutexGuard<'_, HashMap<TopicId, OpeningTopic>> {
        self.by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn get(&self, topic_id: &TopicId) -> Option<Arc<OpenTopic>> {
        self.by_id().get(topic_id)?.get().cloned()
    }

    /// A topic that failed to open is opened again the next time it is asked
    /// for.
    pub(crate) async fn get_or_open(
        &self,
        topic_id: TopicId,
        opening: impl Future<Output = Result<OpenTopic, ToolNodeError>>,
    ) -> Result<Arc<OpenTopic>, ToolNodeError> {
        let cell = self.by_id().entry(topic_id).or_default().clone();
        let open = cell
            .get_or_try_init(|| async { opening.await.map(Arc::new) })
            .await?
            .clone();
        let was_removed_while_opening = self
            .by_id()
            .get(&topic_id)
            .is_none_or(|current| !Arc::ptr_eq(current, &cell));
        if !was_removed_while_opening {
            self.open_ids.send_if_modified(|ids| ids.insert(topic_id));
        }
        Ok(open)
    }

    pub(crate) fn remove(&self, topic_id: &TopicId) -> Option<Arc<OpenTopic>> {
        let removed = self.by_id().remove(topic_id)?.get().cloned();
        self.open_ids.send_if_modified(|ids| ids.remove(topic_id));
        removed
    }

    pub(crate) fn remove_all(&self) -> Vec<Arc<OpenTopic>> {
        let all: Vec<_> = self.by_id().drain().collect();
        self.open_ids.send_replace(BTreeSet::new());
        all.into_iter()
            .filter_map(|(_, cell)| cell.get().cloned())
            .collect()
    }

    pub(crate) fn open_ids(&self) -> watch::Receiver<BTreeSet<TopicId>> {
        self.open_ids.subscribe()
    }
}

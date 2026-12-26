use std::collections::{BTreeMap, BTreeSet};

use futures::TryStreamExt;
use p2panda::{
    Topic, VerifyingKey,
    operation::{LogId, Operation},
};
use p2panda_core::SeqNum;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use tool_relay::{
    AuthorLog, ChangeNumber, Heights, OperationRelay, RefusedLog, Wanted, author_log_of, seq_num_of,
};

use crate::ToolNodeError;

pub(crate) type TopicHeights = BTreeMap<Topic, Heights>;

pub(crate) async fn our_heights(
    signed_logs: &SqliteStore,
    topic: &Topic,
) -> Result<Heights, ToolNodeError> {
    let by_author: BTreeMap<VerifyingKey, Vec<LogId>> = signed_logs
        .resolve(topic)
        .await
        .map_err(ToolNodeError::database)?;
    let mut heights = Heights::new();
    for (author, log_ids) in by_author {
        let log_heights = signed_logs
            .get_log_heights(&author, &log_ids)
            .await
            .map_err(ToolNodeError::database)?;
        let Some(log_heights) = log_heights else {
            continue;
        };
        heights.extend(
            log_heights
                .into_iter()
                .map(|(log_id, height)| (AuthorLog { author, log_id }, height)),
        );
    }
    Ok(heights)
}

pub(crate) async fn our_heights_of(
    signed_logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
) -> Result<TopicHeights, ToolNodeError> {
    let mut ours = TopicHeights::new();
    for topic in topics {
        ours.insert(topic, our_heights(signed_logs, &topic).await?);
    }
    Ok(ours)
}

async fn operations_after(
    signed_logs: &SqliteStore,
    log: &AuthorLog,
    after: Option<SeqNum>,
) -> Result<Vec<Operation>, ToolNodeError> {
    signed_logs
        .log_entries(&log.author, &log.log_id, after, None)
        .map_err(ToolNodeError::database)?
        .map_err(ToolNodeError::database)
        .and_then(|entry| async move {
            Operation::try_from(entry.entry).map_err(ToolNodeError::database)
        })
        .try_collect()
        .await
}

#[derive(Default)]
pub(crate) struct RelayState {
    pub relay_heights: TopicHeights,
    pub last_changes: BTreeMap<Topic, ChangeNumber>,
    /// Not handed to it again while the node runs.
    pub refused: BTreeSet<(Topic, AuthorLog)>,
}

impl RelayState {
    pub(crate) fn keep_only(&mut self, open: &BTreeSet<Topic>) {
        self.relay_heights.retain(|topic, _| open.contains(topic));
        self.last_changes.retain(|topic, _| open.contains(topic));
    }

    pub(crate) async fn fetch_changes(
        &mut self,
        relay: &dyn OperationRelay,
        open: &BTreeSet<Topic>,
    ) -> Result<(), ToolNodeError> {
        let since = open
            .iter()
            .map(|topic| {
                (
                    *topic,
                    self.last_changes.get(topic).copied().unwrap_or_default(),
                )
            })
            .collect();
        let changes = relay.changes(&since).await.map_err(ToolNodeError::relay)?;
        for topic in open {
            self.relay_heights.entry(*topic).or_default();
        }
        for (topic, changes) in changes {
            self.relay_heights
                .entry(topic)
                .or_default()
                .extend(changes.heights);
            self.last_changes.insert(topic, changes.last);
        }
        Ok(())
    }

    pub(crate) fn list_missing_here(&self, ours: &TopicHeights) -> Wanted {
        let mut wanted = Wanted::new();
        for (topic, held) in &self.relay_heights {
            let ours = ours.get(topic);
            for (log, height) in held {
                let our_height = ours.and_then(|ours| ours.get(log)).copied();
                if our_height.is_none_or(|ours| ours < *height) {
                    wanted.entry(*topic).or_default().insert(*log, our_height);
                }
            }
        }
        wanted
    }

    pub(crate) async fn list_missing_on_relay(
        &self,
        signed_logs: &SqliteStore,
        ours: &TopicHeights,
    ) -> Result<BTreeMap<Topic, Vec<Operation>>, ToolNodeError> {
        let mut missing = BTreeMap::new();
        for (topic, ours) in ours {
            let held = self.relay_heights.get(topic);
            let mut missing_of_topic = Vec::new();
            for (log, height) in ours {
                if self.refused.contains(&(*topic, *log)) {
                    continue;
                }
                let relay_height = held.and_then(|held| held.get(log)).copied();
                if relay_height.is_some_and(|relay_height| relay_height >= *height) {
                    continue;
                }
                missing_of_topic.extend(operations_after(signed_logs, log, relay_height).await?);
            }
            if !missing_of_topic.is_empty() {
                missing.insert(*topic, missing_of_topic);
            }
        }
        Ok(missing)
    }

    pub(crate) fn record_stored(
        &mut self,
        handed: &BTreeMap<Topic, Vec<Operation>>,
        refused: Vec<RefusedLog>,
    ) {
        for refused in &refused {
            log::warn!(
                "The relay turned down log {} of {}: {:?}",
                refused.log,
                refused.topic,
                refused.refusal
            );
            self.refused.insert((refused.topic, refused.log));
        }
        for (topic, operations) in handed {
            let held = self.relay_heights.entry(*topic).or_default();
            for operation in operations {
                if self.refused.contains(&(*topic, author_log_of(operation))) {
                    continue;
                }
                let height = held.entry(author_log_of(operation)).or_default();
                *height = (*height).max(seq_num_of(operation));
            }
        }
    }
}

pub(crate) async fn holds_all_of(
    held: &TopicHeights,
    signed_logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
    author: VerifyingKey,
) -> Result<bool, ToolNodeError> {
    for topic in topics {
        let Some(held) = held.get(&topic) else {
            return Ok(false);
        };
        let delivered = our_heights(signed_logs, &topic)
            .await?
            .into_iter()
            .filter(|(log, _)| log.author == author)
            .all(|(log, height)| held.get(&log).is_some_and(|held| *held >= height));
        if !delivered {
            return Ok(false);
        }
    }
    Ok(true)
}

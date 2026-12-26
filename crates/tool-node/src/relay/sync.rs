//! One exchange with the relay over the topics a node has open: what changed
//! there since the last one is asked, what the relay has beyond this device
//! is pulled, then what this device has beyond the relay is pushed.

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

/// How far each log of each topic is held, by this device or by the relay.
pub(crate) type TopicHeights = BTreeMap<Topic, Heights>;

/// What this device holds of a topic's logs, in its p2panda store.
pub(crate) async fn our_heights(
    logs: &SqliteStore,
    topic: &Topic,
) -> Result<Heights, ToolNodeError> {
    let by_author: BTreeMap<VerifyingKey, Vec<LogId>> =
        logs.resolve(topic).await.map_err(ToolNodeError::database)?;
    let mut heights = Heights::new();
    for (author, log_ids) in by_author {
        let log_heights = logs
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
    logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
) -> Result<TopicHeights, ToolNodeError> {
    let mut ours = TopicHeights::new();
    for topic in topics {
        ours.insert(topic, our_heights(logs, &topic).await?);
    }
    Ok(ours)
}

async fn operations_after(
    logs: &SqliteStore,
    log: &AuthorLog,
    after: Option<SeqNum>,
) -> Result<Vec<Operation>, ToolNodeError> {
    logs.log_entries(&log.author, &log.log_id, after, None)
        .map_err(ToolNodeError::database)?
        .map_err(ToolNodeError::database)
        .and_then(|entry| async move {
            Operation::try_from(entry.entry).map_err(ToolNodeError::database)
        })
        .try_collect()
        .await
}

/// What a device knows of the relay from one exchange to the next.
#[derive(Default)]
pub(crate) struct RelayState {
    /// What the relay holds of each topic open.
    pub relay_heights: TopicHeights,
    /// The last change of each topic open the relay told of.
    pub last_changes: BTreeMap<Topic, ChangeNumber>,
    /// Logs the relay turned down: not handed to it again while the node
    /// runs.
    pub refused: BTreeSet<(Topic, AuthorLog)>,
}

impl RelayState {
    /// Forgets what it knew of topics no longer open: if one opens again,
    /// the relay is asked about it from the start.
    pub(crate) fn keep_only(&mut self, open: &BTreeSet<Topic>) {
        self.relay_heights.retain(|topic, _| open.contains(topic));
        self.last_changes.retain(|topic, _| open.contains(topic));
    }

    /// Asks what changed of the open topics since the last time.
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

    /// The logs the relay holds further than `ours`, from where `ours`
    /// ends.
    pub(crate) fn wanted(&self, ours: &TopicHeights) -> Wanted {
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

    /// What this device holds beyond the relay of the logs it has not
    /// turned down.
    pub(crate) async fn missing(
        &self,
        logs: &SqliteStore,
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
                missing_of_topic.extend(operations_after(logs, log, relay_height).await?);
            }
            if !missing_of_topic.is_empty() {
                missing.insert(*topic, missing_of_topic);
            }
        }
        Ok(missing)
    }

    /// Counts what was handed to the relay as held, but for the logs it
    /// turned down.
    pub(crate) fn stored(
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

/// Whether `held`, what the relay had of the topics when last asked, has
/// everything `author` wrote in them.
pub(crate) async fn holds_all_of(
    held: &TopicHeights,
    logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
    author: VerifyingKey,
) -> Result<bool, ToolNodeError> {
    for topic in topics {
        let Some(held) = held.get(&topic) else {
            return Ok(false);
        };
        let delivered = our_heights(logs, &topic)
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

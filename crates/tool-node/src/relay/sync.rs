//! One exchange with the relay over the topics a node has open: what the
//! relay has beyond this device is pulled, then what this device has beyond
//! the relay is pushed, each in one request.

use std::collections::BTreeMap;

use futures::TryStreamExt;
use p2panda::{
    Topic, VerifyingKey,
    operation::{LogId, Operation},
    streams::StreamPublisher,
};
use p2panda_core::SeqNum;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use serde::Serialize;
use tool_relay::held_by_relay;

use super::{AuthorLog, Heights, OperationRelay, RelayedOperation};

/// How far each log of each topic is held, by this device or by the relay.
pub(crate) type TopicHeights = BTreeMap<Topic, Heights>;

/// What this device holds of a topic's logs, in its p2panda store.
async fn our_heights(logs: &SqliteStore, topic: &Topic) -> Result<Heights, anyhow::Error> {
    let by_author: BTreeMap<VerifyingKey, Vec<LogId>> = logs.resolve(topic).await?;
    let mut heights = Heights::new();
    for (author, log_ids) in by_author {
        let Some(log_heights) = logs.get_log_heights(&author, &log_ids).await? else {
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

/// What this device holds of each of the topics.
pub(crate) async fn our_heights_of(
    logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
) -> Result<TopicHeights, anyhow::Error> {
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
) -> Result<Vec<RelayedOperation>, anyhow::Error> {
    let operations: Vec<Operation> = logs
        .log_entries(&log.author, &log.log_id, after, None)?
        .map_err(anyhow::Error::from)
        .and_then(|entry| async move { Ok(Operation::try_from(entry.entry)?) })
        .try_collect()
        .await?;
    Ok(operations
        .into_iter()
        .map(|operation| RelayedOperation {
            header: operation.header,
            body: operation.body,
        })
        .collect())
}

/// What one request to the relay brought.
pub(crate) struct Pulled {
    /// Some of what the relay has beyond this device, by topic. The relay
    /// gives a topic's operations some at a time: none came once it is
    /// asked again from where they end and nothing comes.
    pub operations: BTreeMap<Topic, Vec<Operation>>,
    /// What the relay holds of each topic asked about.
    pub theirs: TopicHeights,
}

/// Asks the relay what it has beyond `ours`, which then counts what came as
/// held: by what came, not by the store, which takes it in afterwards.
pub(crate) async fn pull(
    relay: &dyn OperationRelay,
    ours: &mut TopicHeights,
) -> Result<Pulled, anyhow::Error> {
    let synced = relay.sync(ours).await?;
    let theirs = ours
        .iter()
        .map(|(topic, sent)| (*topic, held_by_relay(sent, synced.get(topic))))
        .collect();
    let mut operations = BTreeMap::new();
    for (topic, synced) in synced {
        let Some(ours) = ours.get_mut(&topic) else {
            continue;
        };
        if synced.operations.is_empty() {
            continue;
        }
        for operation in &synced.operations {
            let height = ours.entry(operation.log()).or_default();
            *height = (*height).max(operation.seq());
        }
        let came = synced.operations.into_iter().map(Operation::from);
        operations.insert(topic, came.collect());
    }
    Ok(Pulled { operations, theirs })
}

/// Takes operations that came from the relay into the topic p2panda has
/// them in, which checks them and drops what it already has.
pub(crate) async fn import<M: Serialize>(
    importer: &StreamPublisher<M>,
    operations: Vec<Operation>,
) -> Result<(), anyhow::Error> {
    importer
        .import(futures::stream::iter(operations))
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    Ok(())
}

/// What a push left the relay holding, and whether it had to be handed
/// anything.
pub(crate) struct Pushed {
    pub held: TopicHeights,
    pub anything_went: bool,
}

/// Hands the relay what this device has of the topics beyond `theirs`.
pub(crate) async fn push(
    relay: &dyn OperationRelay,
    logs: &SqliteStore,
    theirs: TopicHeights,
) -> Result<Pushed, anyhow::Error> {
    let mut missing = BTreeMap::new();
    let mut held = TopicHeights::new();
    for (topic, theirs) in theirs {
        let mut held_of_topic = theirs.clone();
        let mut missing_of_topic = Vec::new();
        for (log, height) in our_heights(logs, &topic).await? {
            let relay_height = theirs.get(&log).copied();
            if relay_height.is_some_and(|relay_height| relay_height >= height) {
                continue;
            }
            missing_of_topic.extend(operations_after(logs, &log, relay_height).await?);
            held_of_topic.insert(log, height);
        }
        if !missing_of_topic.is_empty() {
            missing.insert(topic, missing_of_topic);
        }
        held.insert(topic, held_of_topic);
    }
    let anything_went = !missing.is_empty();
    if anything_went {
        relay.store(missing).await?;
    }
    Ok(Pushed {
        held,
        anything_went,
    })
}

/// Whether `held`, what the relay had of the topics when last asked, has
/// everything `author` wrote in them.
pub(crate) async fn holds_all_of(
    held: &TopicHeights,
    logs: &SqliteStore,
    topics: impl IntoIterator<Item = Topic>,
    author: VerifyingKey,
) -> Result<bool, anyhow::Error> {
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

//! Reading a network as it was at some heads, for a migration to carry it
//! over to the network of a newer version.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use tool::{MigratedOp, MigrationInput, Op, Tool, TopicRef};

use super::ToolStore;
use crate::{
    Database, NodeError, Status,
    migration::{MigrationCheck, MigrationGate},
};

/// A public topic and the heads a migration starts from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotTopic {
    pub topic: TopicRef,
    pub heads: Vec<String>,
}

pub enum SnapshotRead {
    /// Some heads are not valid on this device yet: wait for them to arrive.
    Missing(Vec<String>),
    /// Every operation the heads reach, in the order every peer reads them.
    Ops(Vec<MigrationInput>),
}

/// Too many topics or heads would let a version keep phones busy.
pub const MAX_SNAPSHOT_TOPICS: usize = 1_000;
pub const MAX_SNAPSHOT_HEADS: usize = 64;

impl ToolStore {
    /// The heads of every public topic this device has, to carry them over.
    pub fn snapshot(&self) -> Result<Vec<SnapshotTopic>, NodeError> {
        let database = self.database();
        let mut snapshot = Vec::new();
        for topic in database.topics()? {
            if self.is_private(&topic.topic_type) {
                continue;
            }
            let heads = database.heads(&topic.id)?;
            if heads.is_empty() {
                continue;
            }
            snapshot.push(SnapshotTopic {
                topic: TopicRef {
                    topic_type: topic.topic_type,
                    key: topic.key,
                },
                heads,
            });
        }
        snapshot.sort_by(|a, b| a.topic.cmp(&b.topic));
        Ok(snapshot)
    }

    /// The operations `snapshot` reaches, topic after topic in the order the
    /// snapshot lists them, and within one topic each after everything it
    /// depends on, ties going to the smaller hash: the same order on every
    /// peer that has them.
    pub fn snapshot_ops(&self, snapshot: &[SnapshotTopic]) -> Result<SnapshotRead, NodeError> {
        check_size(snapshot)?;
        let database = self.database();
        let mut missing = Vec::new();
        let mut inputs = Vec::new();
        for entry in snapshot {
            match reachable(&database, &entry.heads)? {
                Err(absent) => missing.extend(absent),
                Ok(ops) => {
                    // Heads from another topic would let a version smuggle in
                    // operations from elsewhere.
                    let topic_id = self
                        .tool
                        .topic_id(&entry.topic.topic_type, &entry.topic.key)?;
                    for op in ordered(ops) {
                        let in_topic = database
                            .op(&op.hash)?
                            .is_some_and(|stored| stored.topic == topic_id);
                        if !in_topic {
                            missing.push(op.hash.clone());
                            continue;
                        }
                        inputs.push(MigrationInput {
                            topic: entry.topic.clone(),
                            op,
                        });
                    }
                }
            }
        }
        if missing.is_empty() {
            Ok(SnapshotRead::Ops(inputs))
        } else {
            Ok(SnapshotRead::Missing(missing))
        }
    }

    /// The valid operations `author` signed in this network's public topics
    /// that the snapshot does not reach: written after it, left out of it, or
    /// in a topic it leaves out altogether.
    pub fn outside_snapshot(
        &self,
        snapshot: &[SnapshotTopic],
        author: &str,
    ) -> Result<Vec<(TopicRef, Op)>, NodeError> {
        let database = self.database();
        let mut outside = Vec::new();
        for topic in database.topics()? {
            if self.is_private(&topic.topic_type) {
                continue;
            }
            let topic_ref = TopicRef {
                topic_type: topic.topic_type.clone(),
                key: topic.key.clone(),
            };
            let heads = snapshot
                .iter()
                .find(|entry| entry.topic == topic_ref)
                .map(|entry| entry.heads.as_slice())
                .unwrap_or_default();
            let inside: HashSet<String> = match reachable(&database, heads)? {
                Ok(ops) => ops.into_keys().collect(),
                Err(_) => HashSet::new(),
            };
            for op in database.valid_ops(&topic.id)? {
                if op.author == author && !inside.contains(&op.hash) {
                    outside.push((topic_ref.clone(), op));
                }
            }
        }
        Ok(outside)
    }

    /// Whether the migration's operations would all be accepted by `tool`,
    /// the new version, if `owner` published them in order: tried in a
    /// throwaway store, so nothing half done is ever published. Gives the
    /// check to keep for the new network.
    pub fn try_migration(
        tool: std::sync::Arc<Tool>,
        owner: &str,
        migrated: &[MigratedOp],
    ) -> Result<MigrationCheck, MigrationTrial> {
        let check = MigrationCheck::new(owner, &tool, migrated)
            .map_err(|error| MigrationTrial::Refused(0, error.to_string()))?;
        let database =
            Database::open_in_memory().map_err(|error| MigrationTrial::Store(error.to_string()))?;
        let store = ToolStore::with_migration(tool, database, MigrationGate::from(check.clone()))
            .map_err(|error| MigrationTrial::Store(error.to_string()))?;
        let mut seqs: BTreeMap<String, u64> = BTreeMap::new();
        for (index, op) in migrated.iter().enumerate() {
            let refused = |error: NodeError| MigrationTrial::Refused(index, error.to_string());
            let topic = store
                .topic(&op.topic.topic_type, &op.topic.key)
                .map_err(refused)?;
            let deps = store
                .prepare(&topic.id, owner, &op.op_type, &op.payload, Some(&op.origin))
                .map_err(refused)?;
            let seq = seqs.entry(topic.id.to_string()).or_default();
            let hash = blake3::hash(format!("trial {index}").as_bytes())
                .to_hex()
                .to_string();
            let trial = Op {
                hash: hash.clone(),
                author: owner.to_string(),
                timestamp: 0,
                op_type: op.op_type.clone(),
                payload: op.payload.clone(),
                deps,
                origin: Some(op.origin.clone()),
            };
            store.receive(&topic.id, *seq, &trial).map_err(refused)?;
            *seq += 1;
            let status = store
                .database()
                .op(&hash)
                .map_err(|error| refused(error.into()))?;
            if !status.is_some_and(|stored| stored.status == Status::Valid) {
                return Err(MigrationTrial::Refused(
                    index,
                    "the new rules refuse it".to_string(),
                ));
            }
        }
        Ok(check)
    }
}

/// A snapshot may name each topic once, and only so many.
pub fn check_size(snapshot: &[SnapshotTopic]) -> Result<(), NodeError> {
    let topics: BTreeSet<&TopicRef> = snapshot.iter().map(|entry| &entry.topic).collect();
    let too_large = snapshot.len() > MAX_SNAPSHOT_TOPICS
        || topics.len() != snapshot.len()
        || snapshot
            .iter()
            .any(|entry| entry.heads.is_empty() || entry.heads.len() > MAX_SNAPSHOT_HEADS);
    if too_large {
        return Err(NodeError::BadSnapshot);
    }
    Ok(())
}

#[derive(thiserror::Error, Debug)]
pub enum MigrationTrial {
    #[error("the new rules refuse migrated operation number {0}: {1}")]
    Refused(usize, String),
    #[error("the migration could not be tried: {0}")]
    Store(String),
}

/// Every valid operation the heads reach, or the hashes that are not valid
/// on this device (yet).
fn reachable(
    database: &Database,
    heads: &[String],
) -> Result<Result<BTreeMap<String, Op>, Vec<String>>, NodeError> {
    let mut found = BTreeMap::new();
    let mut missing = Vec::new();
    let mut to_visit: Vec<String> = heads.to_vec();
    let mut visited = BTreeSet::new();
    while let Some(hash) = to_visit.pop() {
        if !visited.insert(hash.clone()) {
            continue;
        }
        match database.valid_op(&hash)? {
            None => missing.push(hash),
            Some(stored) => {
                to_visit.extend(stored.op.deps.iter().cloned());
                found.insert(hash, stored.op);
            }
        }
    }
    Ok(if missing.is_empty() {
        Ok(found)
    } else {
        Err(missing)
    })
}

/// Each operation after those it depends on; among those ready at once, the
/// smaller hash first.
fn ordered(ops: BTreeMap<String, Op>) -> Vec<Op> {
    let mut waiting_on: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (hash, op) in &ops {
        let deps: BTreeSet<&String> = op
            .deps
            .iter()
            .filter(|dep| ops.contains_key(*dep))
            .collect();
        waiting_on.insert(hash.clone(), deps.len());
        for dep in deps {
            dependents
                .entry(dep.clone())
                .or_default()
                .push(hash.clone());
        }
    }
    let mut ready: BTreeSet<String> = waiting_on
        .iter()
        .filter(|(_, waiting)| **waiting == 0)
        .map(|(hash, _)| hash.clone())
        .collect();
    let mut order = Vec::with_capacity(ops.len());
    let mut ops = ops;
    while let Some(hash) = ready.pop_first() {
        for dependent in dependents.remove(&hash).unwrap_or_default() {
            let waiting = waiting_on
                .get_mut(&dependent)
                .expect("every dependent is counted");
            *waiting -= 1;
            if *waiting == 0 {
                ready.insert(dependent);
            }
        }
        order.push(ops.remove(&hash).expect("each hash is ready once"));
    }
    order
}

//! A relay in memory, for tests of devices that only meet through it. Like
//! the real one, it keeps each log as a chain and numbers every change; it
//! checks no signature and no blob against its name.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use bytes::Bytes;
use p2panda::{
    SigningKey, Topic,
    operation::{Extensions, Header, Operation},
};
use p2panda_core::Body;
use tool::{Author, BlobHash, ToolId};

use crate::{
    AuthorLog, BlobRelay, ChangeNumber, Changes, OperationRelay, Refusal, RefusedLog, RelayBlob,
    Relays, SeqNum, Wanted, author_log_of, encoded_length, seq_num_of, size_at_front,
};

#[derive(Default)]
struct HeldLog {
    operations: BTreeMap<SeqNum, Operation>,
    changed: ChangeNumber,
}

#[derive(Default)]
struct Held {
    logs: BTreeMap<Topic, BTreeMap<AuthorLog, HeldLog>>,
    last_change: u64,
}

impl Held {
    fn keep(&mut self, topic: Topic, operation: Operation) {
        self.last_change += 1;
        let log = self
            .logs
            .entry(topic)
            .or_default()
            .entry(author_log_of(&operation))
            .or_default();
        log.changed = ChangeNumber(self.last_change);
        log.operations.insert(seq_num_of(&operation), operation);
    }

    /// Why the relay would not keep the operation next in its log, if it
    /// would not; `Ok(false)` for one it holds already.
    fn refusal(&self, topic: &Topic, operation: &Operation) -> Result<bool, Refusal> {
        let held = self
            .logs
            .get(topic)
            .and_then(|logs| logs.get(&author_log_of(operation)));
        let last = held.and_then(|log| log.operations.last_key_value());
        let next = last.map_or(0, |(seq, _)| seq + 1);
        let seq = seq_num_of(operation);
        if seq < next {
            return Ok(false);
        }
        if seq > next {
            return Err(Refusal::NotNext { seq, next });
        }
        let before = last.map(|(_, before)| before.hash);
        if operation.header.backlink != before {
            return Err(Refusal::NotLinked { seq });
        }
        Ok(true)
    }
}

/// Cheap to clone: every clone is the same relay.
#[derive(Clone, Default)]
pub struct MemRelay {
    held: Arc<Mutex<Held>>,
    blobs: Arc<Mutex<BTreeMap<BlobHash, Bytes>>>,
}

impl MemRelay {
    pub fn relays(&self) -> Relays {
        Relays {
            operations: Arc::new(self.clone()),
            blobs: Arc::new(self.clone()),
        }
    }

    /// How many operations the relay holds of `author`, in any topic.
    pub fn count_operations_of(&self, author: &Author) -> usize {
        self.held
            .lock()
            .unwrap()
            .logs
            .values()
            .flat_map(|logs| logs.iter())
            .filter(|(log, _)| log.author.as_bytes() == author.as_bytes())
            .map(|(_, log)| log.operations.len())
            .sum()
    }

    /// Every operation the relay holds of the topic, as anyone could read
    /// them.
    pub fn operations_of(&self, topic: &Topic) -> Vec<Operation> {
        let held = self.held.lock().unwrap();
        let logs = held
            .logs
            .get(topic)
            .into_iter()
            .flat_map(|logs| logs.values());
        logs.flat_map(|log| log.operations.values().cloned())
            .collect()
    }

    /// Keeps the operations in the topic whatever they are, as a relay that
    /// does not check them would.
    pub fn insert_unchecked(&self, topic: Topic, operations: Vec<Operation>) {
        let mut held = self.held.lock().unwrap();
        for operation in operations {
            held.keep(topic, operation);
        }
    }

    pub fn holds_blob(&self, blob: &BlobHash) -> bool {
        self.blobs.lock().unwrap().contains_key(blob)
    }

    /// Every blob's encoding the relay holds, as anyone could read them.
    pub fn blob_encodings(&self) -> Vec<Bytes> {
        self.blobs.lock().unwrap().values().cloned().collect()
    }

    /// Keeps the bytes under the name whatever they are, as a relay that
    /// does not check them would.
    pub fn insert_blob_unchecked(&self, blob: BlobHash, encoded: Bytes) {
        self.blobs.lock().unwrap().insert(blob, encoded);
    }
}

#[async_trait::async_trait]
impl OperationRelay for MemRelay {
    async fn changes(
        &self,
        since: &BTreeMap<Topic, ChangeNumber>,
    ) -> Result<BTreeMap<Topic, Changes>, anyhow::Error> {
        let held = self.held.lock().unwrap();
        let mut changed = BTreeMap::new();
        for (topic, since) in since {
            let Some(logs) = held.logs.get(topic) else {
                continue;
            };
            let after: Vec<_> = logs
                .iter()
                .filter(|(_, log)| log.changed > *since)
                .collect();
            let Some(last) = after.iter().map(|(_, log)| log.changed).max() else {
                continue;
            };
            let heights = after
                .iter()
                .filter_map(|(id, log)| Some((**id, *log.operations.last_key_value()?.0)))
                .collect();
            changed.insert(*topic, Changes { heights, last });
        }
        Ok(changed)
    }

    async fn operations(
        &self,
        wanted: &Wanted,
    ) -> Result<BTreeMap<Topic, Vec<Operation>>, anyhow::Error> {
        let held = self.held.lock().unwrap();
        let mut found = BTreeMap::new();
        for (topic, logs) in wanted {
            let Some(held_logs) = held.logs.get(topic) else {
                continue;
            };
            // Few at a time, so the node asks again as it does of a real
            // relay.
            let above: Vec<Operation> = logs
                .iter()
                .filter_map(|(log, height)| Some((held_logs.get(log)?, height)))
                .flat_map(|(log, height)| {
                    log.operations
                        .iter()
                        .filter(move |(seq, _)| height.is_none_or(|height| **seq > height))
                        .map(|(_, operation)| operation.clone())
                })
                .take(2)
                .collect();
            if !above.is_empty() {
                found.insert(*topic, above);
            }
        }
        Ok(found)
    }

    async fn store(
        &self,
        _network: &ToolId,
        operations: BTreeMap<Topic, Vec<Operation>>,
    ) -> Result<Vec<RefusedLog>, anyhow::Error> {
        let mut held = self.held.lock().unwrap();
        let mut refused: Vec<RefusedLog> = Vec::new();
        for (topic, operations) in operations {
            for operation in operations {
                let log = author_log_of(&operation);
                if refused.iter().any(|r| r.topic == topic && r.log == log) {
                    continue;
                }
                match held.refusal(&topic, &operation) {
                    Ok(true) => held.keep(topic, operation),
                    Ok(false) => {}
                    Err(refusal) => refused.push(RefusedLog {
                        topic,
                        log,
                        refusal,
                    }),
                }
            }
        }
        Ok(refused)
    }
}

#[async_trait::async_trait]
impl BlobRelay for MemRelay {
    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<RelayBlob, anyhow::Error> {
        let Some(encoded) = self.blobs.lock().unwrap().get(blob).cloned() else {
            return Ok(RelayBlob::Missing);
        };
        let size =
            size_at_front(&encoded).ok_or_else(|| anyhow::anyhow!("its encoding has no size"))?;
        if size > max_size {
            return Ok(RelayBlob::TooLarge(size));
        }
        if encoded.len() as u64 > encoded_length(size) {
            anyhow::bail!("its encoding has {} bytes", encoded.len());
        }
        Ok(RelayBlob::Encoded(encoded))
    }

    async fn has(&self, blob: &BlobHash) -> Result<bool, anyhow::Error> {
        Ok(self.holds_blob(blob))
    }

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error> {
        self.blobs.lock().unwrap().entry(*blob).or_insert(encoded);
        Ok(())
    }
}

/// `count` operations `author` signs in `topic`, each linked to the one
/// before it.
pub fn log_of(author: &SigningKey, topic: Topic, count: SeqNum) -> Vec<Operation> {
    let mut log: Vec<Operation> = Vec::new();
    for seq in 0..count {
        let body = format!("pomes {seq}").into_bytes();
        let mut builder = Header::builder().body(&body);
        if let Some(before) = log.last() {
            builder = builder.chain(seq, before.hash);
        }
        let header = builder.build(author, Extensions::from_topic(topic));
        log.push(Operation::from_parts(header, Some(Body::from_bytes(body))));
    }
    log
}

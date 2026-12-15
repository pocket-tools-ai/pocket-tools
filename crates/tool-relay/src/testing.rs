//! A relay in memory, for tests of devices that only meet through it.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use bytes::Bytes;
use p2panda::Topic;
use tool::{Author, BlobHash};

use crate::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, SeqNum, Synced,
    encoded_length, size_at_front,
};

type Logs = BTreeMap<Topic, BTreeMap<AuthorLog, BTreeMap<SeqNum, RelayedOperation>>>;

/// Cheap to clone: every clone is the same relay.
#[derive(Clone, Default)]
pub struct MemRelay {
    logs: Arc<Mutex<Logs>>,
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
    pub fn held_by(&self, author: &Author) -> usize {
        self.logs
            .lock()
            .unwrap()
            .values()
            .flat_map(|logs| logs.iter())
            .filter(|(log, _)| log.author.as_bytes() == author.as_bytes())
            .map(|(_, operations)| operations.len())
            .sum()
    }

    pub fn holds_blob(&self, blob: &BlobHash) -> bool {
        self.blobs.lock().unwrap().contains_key(blob)
    }

    /// Every blob's encoding the relay holds, as anyone could read them.
    pub fn blob_encodings(&self) -> Vec<Bytes> {
        self.blobs.lock().unwrap().values().cloned().collect()
    }
}

#[async_trait::async_trait]
impl OperationRelay for MemRelay {
    async fn sync(
        &self,
        ours: &BTreeMap<Topic, Heights>,
    ) -> Result<BTreeMap<Topic, Synced>, anyhow::Error> {
        Ok(ours
            .iter()
            .map(|(topic, ours)| (*topic, self.sync_topic(topic, ours)))
            .filter(|(_, synced)| !synced.is_empty())
            .collect())
    }

    async fn store(
        &self,
        operations: BTreeMap<Topic, Vec<RelayedOperation>>,
    ) -> Result<(), anyhow::Error> {
        let mut logs = self.logs.lock().unwrap();
        for (topic, operations) in operations {
            let logs = logs.entry(topic).or_default();
            for operation in operations {
                logs.entry(operation.log())
                    .or_default()
                    .entry(operation.seq())
                    .or_insert(operation);
            }
        }
        Ok(())
    }
}

impl MemRelay {
    fn sync_topic(&self, topic: &Topic, ours: &Heights) -> Synced {
        let logs = self.logs.lock().unwrap();
        let no_logs = BTreeMap::new();
        let logs = logs.get(topic).unwrap_or(&no_logs);
        let held = |log: &AuthorLog| logs.get(log)?.keys().next_back().copied();
        let differing = logs
            .keys()
            .chain(ours.keys())
            .map(|log| (*log, held(log)))
            .filter(|(log, held)| *held != ours.get(log).copied())
            .collect();
        // Few at a time, so the node asks again as it does of a real relay.
        let operations = logs
            .iter()
            .flat_map(|(log, operations)| {
                let ours = ours.get(log).copied();
                operations
                    .iter()
                    .filter(move |(seq, _)| ours.is_none_or(|ours| **seq > ours))
                    .map(|(_, operation)| operation.clone())
            })
            .take(2)
            .collect();
        Synced {
            differing,
            operations,
        }
    }
}

#[async_trait::async_trait]
impl BlobRelay for MemRelay {
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error> {
        let blobs = self.blobs.lock().unwrap();
        Ok(blobs.get(blob).and_then(|encoded| size_at_front(encoded)))
    }

    async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<Got, anyhow::Error> {
        let Some(encoded) = self.blobs.lock().unwrap().get(blob).cloned() else {
            return Ok(Got::Missing);
        };
        let size =
            size_at_front(&encoded).ok_or_else(|| anyhow::anyhow!("its encoding has no size"))?;
        if size > max_size {
            return Ok(Got::TooLarge(size));
        }
        if encoded.len() as u64 > encoded_length(size) {
            anyhow::bail!("its encoding has {} bytes", encoded.len());
        }
        Ok(Got::Encoded(encoded))
    }

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error> {
        self.blobs.lock().unwrap().entry(*blob).or_insert(encoded);
        Ok(())
    }
}

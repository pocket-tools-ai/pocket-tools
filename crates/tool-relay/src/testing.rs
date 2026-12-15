//! A relay in memory, for tests of devices that only meet through it.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use bytes::Bytes;
use p2panda::Topic;
use tool::BlobHash;

use crate::{
    AuthorLog, BlobRelay, Heights, OperationRelay, RelayedOperation, Relays, SeqNum, Synced,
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
    pub fn held_by(&self, author: &str) -> usize {
        self.logs
            .lock()
            .unwrap()
            .values()
            .flat_map(|logs| logs.iter())
            .filter(|(log, _)| log.author.to_hex() == author)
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
        let Some(logs) = logs.get(topic) else {
            return Synced {
                heights: Heights::new(),
                operations: Vec::new(),
            };
        };
        let heights = logs
            .iter()
            .filter_map(|(log, operations)| Some((*log, *operations.keys().next_back()?)))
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
            heights,
            operations,
        }
    }
}

#[async_trait::async_trait]
impl BlobRelay for MemRelay {
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error> {
        Ok(self.blobs.lock().unwrap().get(blob).and_then(|encoded| {
            encoded
                .first_chunk::<8>()
                .map(|size| u64::from_le_bytes(*size))
        }))
    }

    async fn get(&self, blob: &BlobHash, max_encoded: u64) -> Result<Option<Bytes>, anyhow::Error> {
        let encoded = self.blobs.lock().unwrap().get(blob).cloned();
        if let Some(encoded) = &encoded
            && encoded.len() as u64 > max_encoded
        {
            anyhow::bail!("its encoding has {} bytes", encoded.len());
        }
        Ok(encoded)
    }

    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error> {
        self.blobs.lock().unwrap().entry(*blob).or_insert(encoded);
        Ok(())
    }
}

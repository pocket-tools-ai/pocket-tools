//! Unlike the real relay, it checks no signature and no blob's hash.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use bytes::Bytes;
use p2panda::{
    SigningKey, Topic,
    operation::{Extensions, Header, Operation},
};
use p2panda_core::Body;
use tool::{Author, BlobHash, BundleHash, InviteCode, NetworkId};

use crate::{
    AuthorLog, BlobRelay, ChangeNumber, Changes, InviteLinks, InvitedTool, LinkedTool,
    OperationRelay, Refusal, RefusedLog, RelayBlob, Relays, SeqNum, Wanted, author_log_of,
    blob_size_from_encoding, encoded_length, seq_num_of,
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

    /// `Ok(false)` if it is held already.
    fn check_should_keep(&self, topic: &Topic, operation: &Operation) -> Result<bool, Refusal> {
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

#[derive(Clone, Default)]
pub struct MemRelay {
    held: Arc<Mutex<Held>>,
    blobs: Arc<Mutex<BTreeMap<BlobHash, Bytes>>>,
    delay: Arc<Mutex<Duration>>,
    failing_blob: Arc<Mutex<Option<BlobHash>>>,
}

impl MemRelay {
    pub fn relays(&self) -> Relays {
        Relays {
            operations: Arc::new(self.clone()),
            blobs: Arc::new(self.clone()),
        }
    }

    pub fn delay_listing_changes(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    pub fn fail_to_send_blob(&self, blob: Option<BlobHash>) {
        *self.failing_blob.lock().unwrap() = blob;
    }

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

    pub fn insert_unchecked(&self, topic: Topic, operations: Vec<Operation>) {
        let mut held = self.held.lock().unwrap();
        for operation in operations {
            held.keep(topic, operation);
        }
    }

    pub fn holds_blob(&self, blob: &BlobHash) -> bool {
        self.blobs.lock().unwrap().contains_key(blob)
    }

    pub fn blob_encodings(&self) -> Vec<Bytes> {
        self.blobs.lock().unwrap().values().cloned().collect()
    }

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
        let delay = *self.delay.lock().unwrap();
        tokio::time::sleep(delay).await;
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
            // Few at a time, so that the node has to ask again.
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
        _network: &NetworkId,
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
                match held.check_should_keep(&topic, &operation) {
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
        if *self.failing_blob.lock().unwrap() == Some(*blob) {
            anyhow::bail!("the relay is down");
        }
        let Some(encoded) = self.blobs.lock().unwrap().get(blob).cloned() else {
            return Ok(RelayBlob::Missing);
        };
        let size = blob_size_from_encoding(&encoded)
            .ok_or_else(|| anyhow::anyhow!("its encoding has no size"))?;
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

struct HeldInviteLink {
    code: InviteCode,
    bundle: BundleHash,
    authors: Vec<Author>,
}

#[derive(Default)]
struct HeldInviteLinks {
    links: BTreeMap<(Author, NetworkId), HeldInviteLink>,
    codes_given: u128,
    is_failing: bool,
}

impl HeldInviteLinks {
    fn new_code(&mut self) -> InviteCode {
        self.codes_given += 1;
        InviteCode::from(self.codes_given.to_be_bytes())
    }

    fn change(
        &mut self,
        device: Author,
        tool: &LinkedTool,
        bundle: &BundleHash,
        gets_new_code: bool,
    ) -> Option<InviteCode> {
        let link = (tool.made_by, tool.network);
        let code = match self.links.get(&link) {
            Some(held) if !held.authors.contains(&device) => return None,
            Some(held) if !gets_new_code => held.code,
            None if tool.made_by != device => return None,
            _ => self.new_code(),
        };
        let held = HeldInviteLink {
            code,
            bundle: *bundle,
            authors: tool.authors.clone(),
        };
        self.links.insert(link, held);
        Some(code)
    }
}

/// The links as one device reaches them. Unlike the real relay's, their codes can be guessed.
#[derive(Clone)]
pub struct MemInviteLinks {
    device: Author,
    held: Arc<Mutex<HeldInviteLinks>>,
}

impl MemInviteLinks {
    pub fn of_device(device: Author) -> Self {
        MemInviteLinks {
            device,
            held: Arc::default(),
        }
    }

    /// The same links, as another device reaches them.
    pub fn from_device(&self, device: Author) -> Self {
        MemInviteLinks {
            device,
            held: self.held.clone(),
        }
    }

    pub fn fail(&self, is_failing: bool) {
        self.held.lock().unwrap().is_failing = is_failing;
    }

    fn reach(&self) -> Result<MutexGuard<'_, HeldInviteLinks>, anyhow::Error> {
        let held = self.held.lock().unwrap();
        if held.is_failing {
            anyhow::bail!("the relay is down");
        }
        Ok(held)
    }
}

#[async_trait::async_trait]
impl InviteLinks for MemInviteLinks {
    async fn open_invite_link(
        &self,
        code: &InviteCode,
    ) -> Result<Option<InvitedTool>, anyhow::Error> {
        let held = self.reach()?;
        let mut links = held.links.iter();
        Ok(links.find_map(|((author, _), held)| {
            (held.code == *code).then_some(InvitedTool {
                author: *author,
                bundle: held.bundle,
            })
        }))
    }

    async fn invite_code_of(
        &self,
        made_by: &Author,
        network: &NetworkId,
    ) -> Result<Option<InviteCode>, anyhow::Error> {
        let held = self.reach()?;
        Ok(held.links.get(&(*made_by, *network)).map(|held| held.code))
    }

    async fn publish_invite_link(
        &self,
        tool: &LinkedTool,
        bundle: &BundleHash,
    ) -> Result<Option<InviteCode>, anyhow::Error> {
        Ok(self.reach()?.change(self.device, tool, bundle, false))
    }

    async fn reset_invite_link(
        &self,
        tool: &LinkedTool,
        bundle: &BundleHash,
    ) -> Result<Option<InviteCode>, anyhow::Error> {
        Ok(self.reach()?.change(self.device, tool, bundle, true))
    }
}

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

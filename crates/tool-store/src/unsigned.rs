//! Writing where there is no network to sign an operation and carry it, as
//! in a tool editor's simulated backend: a store nobody else reaches. What is
//! written is validated as anything this device writes, then taken in as
//! if it had arrived, under a hash made up here.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};

use crate::{
    Branch, ReceivedOp, ReceivedVersionOp, StoreError, ToolStore, Version, VersionOp,
    operations::queries,
};

// Stamped as it is "signed", as p2panda stamps a header with its clock.
fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

/// Stands for the hash a signed operation has: no two operations taken in
/// here share their place in a log.
fn made_up_hash(topic: &TopicId, author: &Author, seq: u64, timestamp: u64) -> OpHash {
    OpHash::of(format!("unsigned:{topic}:{author}:{seq}:{timestamp}").as_bytes())
}

impl ToolStore {
    /// Writes an operation as `author`, if the tool's rules accept it;
    /// gives its hash.
    pub fn write_unsigned(
        &self,
        topic: &TopicId,
        author: &Author,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, StoreError> {
        let written = self.validate_op_to_write(topic, author, op_type, payload, blobs)?;
        let seq = queries::next_seq(&self.database.lock().connection, topic, author)?;
        let timestamp = now_micros();
        let hash = made_up_hash(topic, author, seq, timestamp);
        let op = Op {
            hash,
            timestamp,
            written,
        };
        self.receive(topic, &ReceivedOp { seq, op })?;
        Ok(hash)
    }

    /// Has the tool's author publish what lets this device write under the
    /// rules of the bundle it runs: the version the tool began with, if
    /// none has arrived, and then one with these rules. Refused where the
    /// author could not publish them either.
    pub fn publish_unsigned_versions(&self) -> Result<(), StoreError> {
        if self.versions.published()?.is_empty() {
            self.publish_unsigned_version(self.tool().genesis().rules)?;
        }
        if !self.versions.can_write()? {
            self.publish_unsigned_version(self.tool().rules_hash())?;
        }
        if !self.versions.can_write()? {
            return Err(StoreError::NoVersion);
        }
        Ok(())
    }

    fn publish_unsigned_version(&self, rules: RulesHash) -> Result<(), StoreError> {
        let author = self.tool().genesis().author;
        let published = self.versions.published()?;
        let version = Version {
            bundle: self.tool().bundle().hash(),
            rules,
            parents: published.last().map(Version::hash).into_iter().collect(),
        };
        let head = VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: version.hash(),
        };
        for op in [VersionOp::Version(version), head] {
            self.versions.validate_version_op_to_write(&author, &op)?;
            let seq = self.versions.next_seq(&author)?;
            let timestamp = now_micros();
            self.receive_version(&ReceivedVersionOp {
                hash: made_up_hash(&self.tool().versions_topic_id(), &author, seq, timestamp),
                author,
                seq,
                timestamp,
                op,
            })?;
        }
        Ok(())
    }
}

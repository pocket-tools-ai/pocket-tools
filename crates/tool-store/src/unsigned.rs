//! Writing where there is no network to sign an operation and carry it, as
//! in a tool editor's stand-in: a store nobody else reaches. What is
//! written is validated as anything this device writes, then taken in as
//! if it had arrived, under a hash made up here.

use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};

use crate::{
    ReceivedOp, ReceivedVersionOp, StoreError, ToolStore, VersionOp, operations::now_micros,
};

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
        let deps = self
            .operations
            .prepare(topic, author, op_type, &payload, &blobs)?;
        let seq = self.operations.next_seq(topic, author)?;
        let timestamp = now_micros();
        let hash = made_up_hash(topic, author, seq, timestamp);
        let op = Op {
            hash,
            author: *author,
            timestamp,
            op_type: op_type.to_string(),
            payload,
            blobs,
            rules: self.tool().rules_hash(),
        };
        self.receive(topic, &ReceivedOp { seq, deps, op })?;
        Ok(hash)
    }

    /// Has the tool's author publish what lets this device write under the
    /// rules of the bundle it runs: the version the tool began with, if
    /// none has arrived, and then one with these rules. Refused where the
    /// author could not publish them either.
    pub fn publish_unsigned_versions(&self) -> Result<(), StoreError> {
        if self.versions.published()?.is_empty() {
            self.publish_unsigned_version(self.genesis().rules)?;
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
        let author = self.genesis().author;
        let version = VersionOp::Version {
            bundle: self.tool().bundle().hash(),
            rules,
            accepts: None,
        };
        self.versions.validate_draft(&author, &version)?;
        let seq = self.versions.next_seq(&author)?;
        let timestamp = now_micros();
        self.receive_version(&ReceivedVersionOp {
            hash: made_up_hash(&self.versions_topic_id(), &author, seq, timestamp),
            author,
            seq,
            timestamp,
            op: version,
        })
    }
}

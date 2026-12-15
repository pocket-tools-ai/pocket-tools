//! Writing where there is no network to sign an operation and carry it, as
//! in a tool editor's stand-in: a store nobody else reaches. What is
//! written is validated as anything this device writes, then taken in as
//! if it had arrived, under a hash made up here.

use serde_json::Value;
use tool::{BlobHash, Op, RulesHash, TopicId};

use crate::{StoreError, ToolStore, VersionOp, operations::now_micros};

/// Stands for the hash a signed operation has: no two operations taken in
/// here share their place in a log.
fn made_up_hash(topic: &TopicId, author: &str, seq: u64, timestamp: u64) -> String {
    let place = format!("unsigned:{topic}:{author}:{seq}:{timestamp}");
    blake3::hash(place.as_bytes()).to_hex().to_string()
}

impl ToolStore {
    /// Writes an operation as `author`, if the tool's rules accept it;
    /// gives its hash.
    pub fn write_unsigned(
        &self,
        topic: &TopicId,
        author: &str,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, StoreError> {
        let deps = self
            .operations
            .prepare(topic, author, op_type, &payload, &blobs)?;
        let seq = self.operations.next_seq(topic, author)?;
        let timestamp = now_micros();
        let op = Op {
            hash: made_up_hash(topic, author, seq, timestamp),
            author: author.to_string(),
            timestamp,
            op_type: op_type.to_string(),
            payload,
            deps,
            blobs,
            rules: self.tool().rules_hash().to_string(),
        };
        self.receive(topic, seq, &op)?;
        Ok(op.hash)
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
        let author = &self.genesis().author;
        let version = VersionOp::Version {
            bundle: self.tool().bundle().hash(),
            rules,
            accepts: None,
        };
        self.versions.validate_draft(author, &version)?;
        let topic = self.versions_topic_id();
        let seq = self.versions.next_seq(author)?;
        let timestamp = now_micros();
        let op = Op {
            hash: made_up_hash(&topic, author, seq, timestamp),
            author: author.clone(),
            timestamp,
            op_type: version.op_type().to_string(),
            payload: version.payload(),
            deps: Vec::new(),
            blobs: version.blobs(),
            rules: String::new(),
        };
        self.receive(&topic, seq, &op)
    }
}

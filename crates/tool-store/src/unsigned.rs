//! Writing where there is no network to sign an operation and carry it, as
//! in a tool editor's stand-in: a store nobody else reaches. What is
//! written is validated as anything this device writes, then taken in as
//! if it had arrived, under a hash made up here.

use serde_json::Value;
use tool::{Author, BlobHash, OpHash, RulesHash, TopicId};

use crate::{
    ReceivedVersionOp, StoreError, ToolStore, VersionOp, draft::now_micros, operations::queries,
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
        let draft = self.draft(topic, author, op_type, payload, blobs)?;
        let seq = queries::next_seq(&self.database.lock().connection, topic, author)?;
        let hash = made_up_hash(topic, author, seq, draft.timestamp);
        self.receive(topic, &draft.signed(hash, *author, seq))?;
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

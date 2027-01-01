//! Writing with no network to sign and carry operations: for the simulated
//! backend of a tool's editor, and for what a mutation has not published yet.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId, api::LoggedOp};

use crate::{
    Branch, ReceivedOp, ReceivedVersionOp, StoreError, ToolStore, Version, VersionOp,
    operations::queries,
};

// In microseconds, as p2panda stamps operations.
fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

fn made_up_hash(topic: &TopicId, author: &Author, seq: u64, timestamp: u64) -> OpHash {
    OpHash::of(format!("unsigned:{topic}:{author}:{seq}:{timestamp}").as_bytes())
}

impl ToolStore {
    pub fn write_unsigned(
        &self,
        topic: &TopicId,
        author: &Author,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<LoggedOp, StoreError> {
        let written = self.validate_op_to_write(topic, author, op_type, payload, blobs)?;
        let seq = queries::next_seq(&self.database.lock().connection, topic, author)?;
        let timestamp = now_micros();
        let hash = made_up_hash(topic, author, seq, timestamp);
        let op = Op {
            hash,
            timestamp,
            written,
        };
        self.receive(
            topic,
            &ReceivedOp {
                seq,
                op: op.clone(),
            },
        )?;
        Ok(LoggedOp::at(seq, op))
    }

    /// The tool's first version must have the rules its genesis names, whichever
    /// this device runs.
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
        // Any of them: nobody else gets to see it.
        let author = self.versions.tool_authors()?[0];
        let newest = self.versions.published()?.last().map(Version::hash);
        let missing = match newest {
            Some(newest) => self.versions.history_missing_from_log_of(&author, newest)?,
            None => Vec::new(),
        };
        let version = Version {
            bundle: self.tool().bundle().hash(),
            rules,
            parents: newest.into_iter().collect(),
        };
        let head = VersionOp::SetBranchHead {
            branch: Branch::Main,
            version: version.hash(),
            takes_place_of: newest.into_iter().collect(),
            seen_author_changes: Vec::new(),
        };
        let versions = missing.into_iter().chain([version]);
        for op in versions.map(VersionOp::Version).chain([head]) {
            self.versions.validate_version_op_to_write(&author, &op)?;
            let seq = self.versions.next_seq(&author)?;
            let timestamp = now_micros();
            self.receive_version(&ReceivedVersionOp {
                hash: made_up_hash(&self.tool().versions_topic_id(), &author, seq, timestamp),
                author,
                seq,
                timestamp,
                is_by_an_author: true,
                op,
            })?;
        }
        Ok(())
    }
}

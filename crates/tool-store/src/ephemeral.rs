//! Short-lived messages as far as a store goes: it keeps none, and says
//! which ones the tool's rules let through.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{Rejection, RulesHash, SchemaMismatch, TopicId};

use crate::{StoreError, ToolStore};

/// What a short-lived message may weigh, as JSON.
pub const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;

#[derive(thiserror::Error, Debug)]
pub enum EphemeralRefusal {
    #[error(
        "the short-lived message was not sent: it weighs {bytes} bytes, and short-lived messages take up to {max}",
        max = MAX_EPHEMERAL_BYTES
    )]
    TooLarge { bytes: usize },
    #[error("the short-lived message was not sent: {0}")]
    Schema(SchemaMismatch),
    #[error("the short-lived message was not sent: {0}")]
    Rules(Rejection),
    #[error("the short-lived message was not sent: {0}")]
    NotJson(#[from] serde_json::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// A short-lived message as it travels.
#[derive(Serialize, Deserialize)]
pub struct EphemeralBody {
    #[serde(rename = "type")]
    pub message_type: String,
    pub payload: Value,
    /// The hash of the rules it was sent under, like an operation's.
    pub rules: RulesHash,
}

impl ToolStore {
    /// The message as it travels from this device, written under the rules
    /// of the bundle it runs: refused unless it fits the schema of its type
    /// and weighs no more than a short-lived message may.
    pub fn outgoing_ephemeral(
        &self,
        topic_id: &TopicId,
        message_type: &str,
        payload: Value,
    ) -> Result<Vec<u8>, EphemeralRefusal> {
        let topic_type = self
            .topics
            .topic_type(topic_id)?
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        if !self.versions.can_write()? {
            return Err(StoreError::NoVersion.into());
        }
        let rules = self.tool().rules_hash();
        self.validate_ephemeral(&rules, &topic_type, message_type, &payload)?;
        let body = serde_json::to_vec(&EphemeralBody {
            message_type: message_type.to_string(),
            payload,
            rules,
        })?;
        if body.len() > MAX_EPHEMERAL_BYTES {
            return Err(EphemeralRefusal::TooLarge { bytes: body.len() });
        }
        Ok(body)
    }

    /// A short-lived message against the rules with this hash.
    pub fn validate_ephemeral(
        &self,
        rules: &RulesHash,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), EphemeralRefusal> {
        self.tool()
            .validate_ephemeral(rules, topic_type, message_type, payload)
            .map_err(|rejection| match rejection {
                Rejection::UnknownOpType(unknown) => StoreError::from(unknown).into(),
                Rejection::Schema(mismatch) => EphemeralRefusal::Schema(mismatch),
                other => EphemeralRefusal::Rules(other),
            })
    }
}

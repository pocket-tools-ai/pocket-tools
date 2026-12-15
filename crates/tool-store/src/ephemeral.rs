//! Short-lived messages as far as a store goes: it keeps none, and says
//! which ones the tool's rules let through.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{Rejection, RulesHash, TopicId};

use crate::{StoreError, ToolStore};

/// What a short-lived message may weigh, as JSON.
pub const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;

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
    ) -> Result<Vec<u8>, StoreError> {
        let topic_type = self
            .operations
            .topic_type(topic_id)?
            .ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        if !self.versions.can_write()? {
            return Err(StoreError::NoVersion);
        }
        let rules = self.tool().rules_hash();
        self.validate_ephemeral(&rules, &topic_type, message_type, &payload)?;
        let body = serde_json::to_vec(&EphemeralBody {
            message_type: message_type.to_string(),
            payload,
            rules,
        })
        .map_err(|error| StoreError::EphemeralRefused(error.to_string()))?;
        if body.len() > MAX_EPHEMERAL_BYTES {
            return Err(StoreError::EphemeralRefused(format!(
                "it weighs {} bytes, and short-lived messages take up to {MAX_EPHEMERAL_BYTES}",
                body.len()
            )));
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
    ) -> Result<(), StoreError> {
        self.tool()
            .validate_ephemeral(rules, topic_type, message_type, payload)
            .map_err(|rejection| match rejection {
                Rejection::UnknownOpType(unknown) => StoreError::from(unknown),
                Rejection::Schema(mismatch) => StoreError::EphemeralRefused(mismatch.to_string()),
                other => StoreError::EphemeralRefused(other.to_string()),
            })
    }
}

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{RulesHash, SchemaMismatch, TopicId};

use crate::{StoreError, ToolStore};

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
    NotJson(#[from] serde_json::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Serialize, Deserialize)]
pub struct EphemeralBody {
    #[serde(rename = "type")]
    pub message_type: String,
    pub payload: Value,
    pub rules: RulesHash,
}

impl ToolStore {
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

    pub fn validate_ephemeral(
        &self,
        rules: &RulesHash,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), EphemeralRefusal> {
        self.tool()
            .ephemeral_schema(rules, topic_type, message_type)
            .map_err(StoreError::from)?
            .check(payload)
            .map_err(EphemeralRefusal::Schema)
    }
}

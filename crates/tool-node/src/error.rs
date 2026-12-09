use tool::UnknownOpType;

use crate::{DatabaseError, processors};

/// Why a processor refused an operation.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    Dependencies(#[from] processors::dependencies::Rejection),
    #[error(transparent)]
    Schema(#[from] tool::SchemaRejection),
    #[error(transparent)]
    Validation(#[from] tool::RulesRejection),
    #[error(transparent)]
    Rules(#[from] processors::rules::Rejection),
    #[error(transparent)]
    Version(#[from] crate::versions::VersionRejection),
}

#[derive(thiserror::Error, Debug)]
pub enum NodeError {
    #[error("there is no topic {0} in this tool")]
    UnknownTopic(String),
    #[error("topic type {0} is private: start one with createSpace, or join one with joinSpace")]
    PrivateTopicType(String),
    #[error("topic type {0} is not private")]
    PublicTopicType(String),
    #[error(transparent)]
    UnknownTopicType(#[from] UnknownOpType),
    #[error("the tool's rules refuse it: {0}")]
    Rejected(#[from] Rejection),
    #[error("the short-lived message was not sent: {0}")]
    EphemeralRefused(String),
    #[error(
        "the tool can't be written to yet: the version this device runs has not arrived from the tool's author"
    )]
    NoVersion,
    #[error(transparent)]
    Database(#[from] DatabaseError),
}

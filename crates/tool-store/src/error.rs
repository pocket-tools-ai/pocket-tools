use tool::UnknownOpType;

use super::{database::DatabaseError, versions::VersionRejection};

/// Why an operation this device is about to write is refused.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    Rules(#[from] tool::Rejection),
    #[error(transparent)]
    Version(#[from] VersionRejection),
}

#[derive(thiserror::Error, Debug)]
pub enum StoreError {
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
    #[error("the tool's rules can't judge it yet: {0}")]
    NamesMissingOp(#[from] tool::MissingOp),
    #[error(
        "the tool can't be written to yet: the version this device runs has not arrived from the tool's author. Try again in a moment"
    )]
    NoVersion,
    #[error(transparent)]
    Database(#[from] DatabaseError),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError::Database(error.into())
    }
}

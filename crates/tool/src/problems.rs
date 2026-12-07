use serde::Serialize;

use crate::sandbox::SandboxError;

/// Something in a tool's files that would stop every node from using its
/// rules.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Serialize)]
#[error("{file} {kind}")]
pub struct Problem {
    /// The file inside the tool, such as `topics/votes/ops/vote/schema.json`.
    pub file: String,
    #[serde(flatten)]
    pub kind: ProblemKind,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "kebab-case")]
pub enum ProblemKind {
    #[error("is not a valid JSON Schema: {0}")]
    InvalidSchema(String),
    #[error("is not valid JavaScript: {0}")]
    InvalidScript(String),
    #[error("does not export a function called {0}")]
    NotExported(String),
    #[error("could not be loaded: it {0}")]
    FailedToLoad(String),
}

impl From<SandboxError> for ProblemKind {
    fn from(error: SandboxError) -> Self {
        match error {
            SandboxError::InvalidSource(reason) => ProblemKind::InvalidScript(reason),
            SandboxError::NotExported(function) => ProblemKind::NotExported(function),
            other => ProblemKind::FailedToLoad(other.to_string()),
        }
    }
}

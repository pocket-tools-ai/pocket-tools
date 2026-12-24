use serde::Serialize;

use crate::SandboxError;

/// Something in a tool's files that keeps it from working.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Serialize)]
#[error("{file}: {kind}")]
pub struct Problem {
    /// The file or folder inside the tool, such as
    /// `rules/topics/votes/ops/vote/schema.json` or `rules/topics/votes/ops/vote`.
    pub file: String,
    #[serde(flatten)]
    pub kind: ProblemKind,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "kebab-case")]
pub enum ProblemKind {
    #[error("is missing")]
    MissingFile,
    #[error("is not valid JSON for its purpose: {0}")]
    InvalidJson(String),
    #[error("is not valid UTF-8")]
    NotUtf8,
    #[error("is not a file a tool can have there")]
    UnexpectedFile,
    #[error("{0} is not a usable name: use lowercase letters, digits and dashes")]
    InvalidName(String),
    #[error("needs both a schema.json and a validate.js")]
    IncompleteOpType,
    #[error("is a group operation: a tool can only notify of it, not give it rules")]
    GroupOpRedefined,
    #[error("is a group operation, and its topic type is not private")]
    GroupOpInPublicTopic,
    #[error("shows an operation type that the rules do not have")]
    NotifiesNothing,
    #[error(
        "calls the tool something that is not a name: it takes one line of 80 characters or fewer"
    )]
    NotAName,
    #[error("names the icon {0}, which is not a file beside it")]
    MissingIcon(String),
    #[error("is not an SVG")]
    NotAnSvg,
    #[error("not a valid JSON Schema: {0}")]
    InvalidSchema(String),
    #[error("needs a title the person can read: one line of 80 characters or fewer")]
    NotATitle,
    #[error("has an {0} that is not of an object: its \"type\" must be \"object\"")]
    NotAnObjectSchema(String),
    #[error("needs both a definition.json and an index.js")]
    IncompleteFunction,
    #[error("has the same definition as {0}")]
    FunctionRepeated(String),
    #[error("not valid JavaScript: {0}")]
    InvalidScript(String),
    #[error("does not export a function called {0}")]
    NotExported(String),
    #[error("exports {0} as an async function: it must return its answer synchronously")]
    AsyncExport(String),
    #[error("could not be loaded: it {0}")]
    FailedToLoad(String),
    #[error(
        "is not a tool's genesis: the author's key, a nonce, and the hash of the rules it began with, as lowercase hex"
    )]
    InvalidGenesis,
    #[error("is missing: files are a tool once its genesis says who made it")]
    NobodysFiles,
    #[error("names rules the tool began with that are neither today's nor under history/")]
    GenesisRulesMissing,
    #[error("holds rules that do not hash to its name")]
    HistoryMismatch,
    #[error(
        "is not a file a tool can contain under history/: only earlier rules, as history/<hash>/topics/…"
    )]
    UnexpectedHistoryFile,
    #[error("holds today's rules: rules that were replaced can't come back as they were")]
    RulesCameBack,
    #[error("was {0} in earlier rules: a topic type can't change between public and private")]
    PrivacyChanged(&'static str),
    #[error("{0}")]
    InvalidScenarios(String),
    #[error("{0}")]
    ScenarioUnknownOpType(String),
    #[error("{0}")]
    ScenarioNameTaken(String),
    /// A step the tool says its rules refuse, which they accept.
    #[error("{0}")]
    ScenarioAccepted(String),
    /// A step the tool says its rules accept, which they refuse.
    #[error("{0}")]
    ScenarioRefused(String),
}

impl Problem {
    pub(crate) fn new(file: impl Into<String>, kind: ProblemKind) -> Self {
        Problem {
            file: file.into(),
            kind,
        }
    }
}

impl From<SandboxError> for ProblemKind {
    fn from(error: SandboxError) -> Self {
        match error {
            SandboxError::InvalidSource(reason) => ProblemKind::InvalidScript(reason),
            SandboxError::NotExported(function) => ProblemKind::NotExported(function),
            SandboxError::Async(function) => ProblemKind::AsyncExport(function),
            other => ProblemKind::FailedToLoad(other.to_string()),
        }
    }
}

/// Every problem that keeps these files from being a tool that works.
#[derive(thiserror::Error, Debug)]
#[error("it is not a tool that works: {}", problems_list(.0))]
pub struct ToolError(pub Vec<Problem>);

fn problems_list(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

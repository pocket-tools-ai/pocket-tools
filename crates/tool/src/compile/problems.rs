use serde::Serialize;

use crate::SandboxError;

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, Serialize)]
#[error("{file}: {kind}")]
pub struct Problem {
    /// Or a folder, such as `rules/topics/votes/ops/vote`.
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
    #[error("has the same definition as {0}")]
    DefinitionRepeated(String),
    #[error(
        "is of a query, which only reads: its annotations must say \"readOnlyHint\": true. What writes is a mutation"
    )]
    QueryThatWrites,
    #[error("is of a mutation, and its annotations say that it only reads: then it is a query")]
    MutationThatOnlyReads,
    #[error("exports {0}, which the tool does not have")]
    ExportsNothing(String),
    #[error("is beside a query, which only reads: what calls a mutation is a mutation")]
    QueryThatMutates,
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
    InvalidLanguage(String),
    #[error(
        "does not say the language the tool was made in, which its translations are of, such as \"language\": \"ca\""
    )]
    NoOriginalLanguage,
    #[error("is in a language that manifest.json does not have under \"translations\"")]
    LanguageNotInManifest,
    #[error(
        "has the language the tool was made in under \"translations\" too: its name and purposes are already in it"
    )]
    OriginalTranslated,
    #[error("lacks {0}, which the language the tool was made in has")]
    NotTranslated(String),
    #[error("has {0}, which the language the tool was made in does not have")]
    TranslatesNothing(String),
    #[error("has other {{placeholders}} in the message {0} than the language the tool was made in")]
    PlaceholdersDiffer(String),
    #[error(
        "has the message {0} with plural forms where the language the tool was made in has a single text, or the other way round"
    )]
    PluralDiffers(String),
    #[error("calls translate with {0}, which translations/ does not have")]
    UnknownMessage(String),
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

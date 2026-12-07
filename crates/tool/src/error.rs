#[derive(thiserror::Error, Debug)]
pub enum ToolError {
    #[error("{0} is missing")]
    MissingFile(String),
    #[error("{path} is not valid JSON for its purpose: {reason}")]
    InvalidJson { path: String, reason: String },
    #[error("{0} is not valid UTF-8")]
    NotUtf8(String),
    #[error("{0} is not a file a tool can contain under topics/")]
    UnexpectedTopicFile(String),
    #[error("{0} is not a usable name: use lowercase letters, digits and dashes")]
    InvalidName(String),
    #[error(
        "operation type {op_type} of topic type {topic_type} needs both a schema and a validate file"
    )]
    IncompleteOpType { topic_type: String, op_type: String },
    #[error(
        "{op_type} is a group operation: topic type {topic_type} can only add a notify file for it"
    )]
    GroupOpRedefined { topic_type: String, op_type: String },
    #[error("{op_type} is a group operation, and topic type {topic_type} is not private")]
    GroupOpInPublicTopic { topic_type: String, op_type: String },
    #[error("the manifest's icon, {0}, is not among the tool's files")]
    MissingIcon(String),
    #[error("its rules do not hold: {}", problems_list(.0))]
    Rules(Vec<crate::Problem>),
}

/// Why a tool's files could not be read, written or changed.
#[derive(thiserror::Error, Debug)]
pub enum BundleError {
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("{0} does not exist")]
    Missing(String),
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("{0} is too large to read: it is a library, leave it as it is")]
    TooLargeToRead(String),
    #[error("{0} is not text")]
    NotText(String),
    #[error("the text to replace does not appear in {0}")]
    NothingToReplace(String),
    #[error(
        "the text to replace appears {count} times in {path}: include more of what surrounds it"
    )]
    AmbiguousReplace { path: String, count: usize },
    #[error("the zip unpacks to more than {0} bytes")]
    TooLarge(u64),
    #[error("the zip is not readable: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

fn problems_list(problems: &[crate::Problem]) -> String {
    problems
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

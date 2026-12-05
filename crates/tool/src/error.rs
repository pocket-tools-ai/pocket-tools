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
    #[error("{0} is not a path a tool can contain")]
    InvalidPath(String),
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
    #[error("the bundle unpacks to more than {0} bytes")]
    TooLarge(u64),
    #[error("the bundle is not a readable zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

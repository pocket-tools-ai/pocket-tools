use tool::ToolError;
use tool_store::MAX_BLOB_BYTES;

/// Why an edit, or the answer to a change request, can't be, as things are.
#[derive(thiserror::Error, Debug)]
pub enum VersionRefusal {
    #[error("nothing changed")]
    NothingChanged,
    #[error("{0} is larger than {MAX_BLOB_BYTES} bytes")]
    FileTooLarge(String),
    #[error(transparent)]
    NotATool(#[from] ToolError),
    #[error(
        "the version this device runs has not arrived from the tool's author yet: try again in a moment"
    )]
    RunningVersionNotArrived,
    #[error("only the tool's author answers changes asked for it")]
    NotTheAuthor,
    #[error("that change is not waiting for an answer")]
    NotWaitingForAnAnswer,
    #[error("the change has not arrived yet: try again in a moment")]
    ChangeNotArrived,
    #[error("this change is not what it says: its rules are not the ones it names")]
    NotTheRulesItNames,
}

use tool::ToolError;
use tool_store::{MAX_BLOB_BYTES, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS};

#[derive(thiserror::Error, Debug)]
pub enum VersionRefusal {
    #[error("nothing changed")]
    NothingChanged,
    #[error("{0} is larger than {MAX_BLOB_BYTES} bytes")]
    FileTooLarge(String),
    #[error(transparent)]
    NotATool(#[from] ToolError),
    #[error(
        "the version the change is made on has not arrived from the tool's author yet: try again in a moment"
    )]
    VersionNotArrived,
    #[error("only the tool's author publishes its versions: anyone else asks them for a change")]
    OnlyTheAuthorPublishes,
    #[error("the tool's author publishes new versions: they have nobody to ask for a change")]
    TheAuthorAsksNobody,
    #[error("only the tool's author answers changes asked for it")]
    NotTheAuthor,
    #[error("only whoever asked for a change withdraws it")]
    NotWhoAsked,
    #[error("that change is not waiting for an answer")]
    NotWaitingForAnAnswer,
    #[error("the change has not arrived yet: try again in a moment")]
    ChangeNotArrived,
    #[error("this change is not what it says: its rules are not the ones it names")]
    NotTheRulesItNames,
    #[error("the change is named in more than {MAX_TITLE_CHARS} characters")]
    TitleTooLong,
    #[error("what the change does is told in more than {MAX_SUMMARY_CHARS} characters")]
    SummaryTooLong,
}

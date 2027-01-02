use tool::ToolError;
use tool_store::{MAX_BLOB_BYTES, MAX_NAME_CHARS, MAX_SUMMARY_CHARS, MAX_TITLE_CHARS};

#[derive(thiserror::Error, Debug)]
pub enum VersionRefusal {
    #[error("nothing changed")]
    NothingChanged,
    #[error("{0} is larger than {MAX_BLOB_BYTES} bytes")]
    FileTooLarge(String),
    #[error(transparent)]
    NotATool(#[from] ToolError),
    #[error(
        "the version the change is made on has not arrived from the tool's authors yet: try again in a moment"
    )]
    VersionNotArrived,
    #[error("only the tool's authors publish its versions: anyone else asks them for a change")]
    OnlyAuthorsPublish,
    #[error("the tool's authors publish new versions: they have nobody to ask for a change")]
    AuthorsAskNobody,
    #[error("only the tool's authors answer changes asked for it")]
    OnlyAuthorsAnswer,
    #[error("only the tool's authors say who else is one")]
    OnlyAuthorsChooseAuthors,
    #[error("whoever asks to be an author already is one")]
    IsAnAuthorAlready,
    #[error("that is not one of the tool's authors")]
    IsNotAnAuthor,
    #[error("a tool keeps at least one author")]
    TheLastAuthorStays,
    #[error("whoever asks to be an author says their name")]
    NoName,
    #[error("a name is longer than {MAX_NAME_CHARS} characters")]
    NameTooLong,
    #[error("its authors published two versions at once: they have to be merged first")]
    HasVersionsToMerge,
    #[error("another author published a newer version: this device has to move to it first")]
    NotTheNewestVersion,
    #[error("there are no versions to merge")]
    NothingToMerge,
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

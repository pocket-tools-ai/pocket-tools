/// Every problem that keeps these files from being a tool that works.
#[derive(thiserror::Error, Debug)]
#[error("it is not a tool that works: {}", problems_list(.0))]
pub struct ToolError(pub Vec<crate::Problem>);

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
    #[error("manifest.json is not a manifest: {0}")]
    InvalidManifest(String),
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

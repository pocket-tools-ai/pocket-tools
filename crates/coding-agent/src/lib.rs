mod check;

use std::future::Future;

pub use check::check;
use tool::ToolBundle;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum AgentError {
    #[error("the model's API answered {status}: {message}")]
    Api { status: u16, message: String },
    #[error("the model's API could not be reached: {0}")]
    Network(String),
    #[error("the model declined the request")]
    Refused,
    #[error("the model's answer was cut off before it finished")]
    CutOff,
    #[error("the change took too many steps and was stopped")]
    TooManySteps,
    #[error("the tool still does not load after the change: {}", .0.join("; "))]
    StillBroken(Vec<String>),
    #[error("the model's API answered something unexpected: {0}")]
    UnexpectedAnswer(String),
}

/// Changes a tool as someone asked in their own words, and says what changed.
/// Later requests may build on earlier ones ("a bit smaller", "undo that").
pub trait CodingAgent {
    /// Changes `bundle` in memory; whoever asked decides whether to keep it.
    fn edit(
        &self,
        request: &str,
        bundle: &mut ToolBundle,
    ) -> impl Future<Output = Result<String, AgentError>> + Send;
}

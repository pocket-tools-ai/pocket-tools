//! The tool editor's coding agent. It runs where the tool is, on the phone:
//! a loop that hands the conversation to a coding model, does to a draft of
//! the tool's files what the model asks for, and tells it what came of it,
//! until the model answers in words.
//!
//! It takes two kinds of request. A change may edit the draft, and is done
//! only once the draft passes every check a tool must pass. A question
//! reads and never edits. Either can be dropped at any point: nothing of it
//! stays.

mod check;
mod conversation;
mod draft;
mod gateway;
mod merge;
mod model;
mod render;
#[cfg(feature = "test-support")]
pub mod scripted;
mod stand_in;
mod templates;
mod text;
mod tools;

use std::sync::Arc;

use tool::ToolBundle;

use conversation::Conversation;
pub use draft::Draft;
pub use gateway::{GatewayModel, Session};
pub use merge::{Conflict, Merged, merge};
pub use model::{Block, Message, Model, ModelError, Request, Role, ToolSpec};
pub use render::{NotRendered, PageFinding, RenderReport, Renderer};
pub use stand_in::{StandIn, StandInError};
pub use templates::{TEMPLATE_NAMES, blank, template};
use tools::{Attempt, Mode};

const NAME_IT: &str = include_str!("requests/name_it.md").trim_ascii_end();
const DESCRIBE: &str = include_str!("requests/describe.md").trim_ascii_end();
const RESOLVE: &str = include_str!("requests/resolve.md").trim_ascii_end();

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum EditorError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("the change took too many steps and was dropped")]
    TooManySteps,
    #[error("the tool's manifest can't be read: {0}")]
    UnreadableManifest(String),
}

/// What came of a change request.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct Change {
    /// What the model says it did, for the person.
    pub said: String,
    /// Whether the draft is other than before.
    pub changed: bool,
    /// What the tool is called after it.
    pub name: String,
}

/// One session of editing a tool: the draft, and the conversation so far.
pub struct Editor {
    pub draft: Draft,
    conversation: Conversation,
    renderer: Arc<dyn Renderer>,
}

/// A file as the model is shown it: text, cut short past what is worth
/// reading.
fn shown(contents: Option<&Vec<u8>>) -> String {
    const MAX_SHOWN_BYTES: usize = 20_000;
    let Some(bytes) = contents else {
        return "(no such file)".to_string();
    };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_SHOWN_BYTES)]);
    if bytes.len() > MAX_SHOWN_BYTES {
        format!(
            "```\n{text}\n(… {} more bytes)\n```",
            bytes.len() - MAX_SHOWN_BYTES
        )
    } else {
        format!("```\n{text}\n```")
    }
}

impl Editor {
    /// `renderer` shows the draft each time it is checked.
    pub fn new(model: Arc<dyn Model>, renderer: Arc<dyn Renderer>, draft: Draft) -> Self {
        Editor {
            draft,
            conversation: Conversation::with(model),
            renderer,
        }
    }

    /// Has the model tell the author what a change request does, from
    /// what it changes since `base`, the version it was made on: never from
    /// what whoever asked says it does. Reads only, like a question.
    pub async fn describe(
        &mut self,
        base: &ToolBundle,
        requested: &ToolBundle,
    ) -> Result<String, EditorError> {
        let mut asked = String::from(DESCRIBE);
        let (was, asks) = (base.files(), requested.files());
        let paths: std::collections::BTreeSet<&String> = was.keys().chain(asks.keys()).collect();
        for path in paths
            .into_iter()
            .filter(|path| !draft::kept_by_the_app(path))
        {
            if was.get(path) != asks.get(path) {
                asked.push_str(&format!(
                    "\n\n## {path}\n\nAs it was:\n{}\n\nAs they would have it:\n{}",
                    shown(was.get(path)),
                    shown(asks.get(path)),
                ));
            }
        }
        Ok(self.answer(Mode::Question, asked).await?.said)
    }

    /// Has the model bring a change request's side of each conflicting file
    /// into the draft, keeping what changed in the tool since. Like any
    /// change, it leaves nothing if it fails or is dropped.
    pub async fn resolve(&mut self, conflicts: &[Conflict]) -> Result<Change, EditorError> {
        let mut asked = String::from(RESOLVE);
        for conflict in conflicts {
            asked.push_str(&format!(
                "\n\n## {}\n\nAs it was when they made their change:\n{}\n\nAs the tool has it now, which is the draft's:\n{}\n\nAs their change has it:\n{}",
                conflict.path,
                shown(conflict.base.as_ref()),
                shown(conflict.newest.as_ref()),
                shown(conflict.request.as_ref()),
            ));
        }
        self.answer(Mode::Change, asked).await
    }

    /// Changes the draft as asked. The draft is the same as before unless
    /// this returns that it changed: dropping the call midway, an error, or
    /// a model that gives up leave nothing behind.
    pub async fn request_change(&mut self, request: &str) -> Result<Change, EditorError> {
        let mut asked = format!("Change request: {request}");
        if self.draft.has_placeholder_name() {
            asked.push_str(&format!("\n\n{NAME_IT}"));
        }
        self.answer(Mode::Change, asked).await
    }

    /// Answers a question about the tool as the draft has it. Nothing
    /// changes.
    pub async fn ask(&mut self, question: &str) -> Result<String, EditorError> {
        let asked = format!("Question: {question}");
        Ok(self.answer(Mode::Question, asked).await?.said)
    }

    /// Every request ends here: the model works on a copy of the draft's
    /// files, which become the draft's once it has answered.
    async fn answer(&mut self, mode: Mode, asked: String) -> Result<Change, EditorError> {
        let mut attempt = Attempt::on(&self.draft, mode, &*self.renderer);
        let said = self.conversation.answer(asked, &mut attempt).await?;
        let files = attempt.files;
        let changed = self.draft.becomes(files);
        Ok(Change {
            said,
            changed,
            name: self.draft.name(),
        })
    }
}

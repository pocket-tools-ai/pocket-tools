//! The tool editor's coding agent. It runs where the tool is, on the phone:
//! a loop that hands the conversation to a coding model, does to a draft of
//! the tool's files what the model asks for, and tells it what came of it,
//! until the model answers in words.
//!
//! It takes two kinds of request. A change may edit the draft, and is done
//! only once the draft passes every check a tool must pass. A question
//! reads and never edits. Either can be dropped at any point: nothing of it
//! stays.

mod blank;
mod gateway;
mod mock;
mod model;
#[cfg(feature = "test-support")]
pub mod scripted;
mod tools;

use std::sync::Arc;

use tool::{Tool, ToolBundle};

pub use blank::blank;
pub use gateway::{GatewayModel, Session};
pub use mock::{MockBackend, MockLog, MockMember, MockTopic};
pub use model::{Block, Message, Model, ModelError, Request, Role, ToolSpec};
use tools::{Draft, Mode};

const INSTRUCTIONS: &str = include_str!("instructions.md");
/// How many times the model may answer within one request.
const MAX_TURNS: usize = 40;
/// Past this the oldest requests shrink to what was asked and answered. In
/// bytes of text: a few of them make a token.
const HISTORY_BUDGET: usize = 200_000;
/// Stands for the answer of a model that finished without a word.
const NOTHING_SAID: &str = "Done.";

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum EditorError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("the change took too many steps and was dropped")]
    TooManySteps,
}

/// What came of a change request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// What the model says it did, for the person.
    pub said: String,
    /// Whether the draft is other than before.
    pub changed: bool,
}

/// One request and everything said while it lasted.
struct Exchange {
    /// The request alone, without the files it was sent with.
    asked: String,
    messages: Vec<Message>,
    answered: String,
}

impl Exchange {
    fn short(&self) -> [Message; 2] {
        [
            Message::user(self.asked.clone()),
            Message::assistant(self.answered.clone()),
        ]
    }
}

/// One session of editing a tool: the draft, and the conversation so far.
pub struct Editor {
    model: Arc<dyn Model>,
    /// The version the draft began as, and comes after.
    running: Arc<Tool>,
    /// The draft before any change.
    began: ToolBundle,
    draft: ToolBundle,
    exchanges: Vec<Exchange>,
    changes: Vec<String>,
}

impl Editor {
    /// Starts editing `running`, the version of the tool this device runs.
    pub fn new(model: Arc<dyn Model>, running: Arc<Tool>) -> Self {
        let files = running
            .files()
            .iter()
            .filter(|(path, _)| !tools::kept_by_the_app(path))
            .map(|(path, contents)| (path.clone(), contents.clone()))
            .collect();
        let began = ToolBundle::new(files).expect("a tool's files are inside the tool");
        Editor {
            model,
            running,
            draft: began.clone(),
            began,
            exchanges: Vec::new(),
            changes: Vec::new(),
        }
    }

    /// The tool's files with every finished change in them. Its genesis and
    /// earlier rules are not among them: the app puts them in when the draft
    /// becomes a version.
    pub fn draft(&self) -> &ToolBundle {
        &self.draft
    }

    /// Whether the draft is other than the tool it began as.
    pub fn is_changed(&self) -> bool {
        self.draft != self.began
    }

    /// The draft as the version of the tool it would become: with the
    /// tool's genesis and the rules of every version before.
    pub fn next_version(&self) -> ToolBundle {
        self.draft.clone().as_version_after(&self.running)
    }

    /// What each finished change came back saying, oldest first.
    pub fn changes(&self) -> &[String] {
        &self.changes
    }

    /// Changes the draft as asked. The draft is the same as before unless
    /// this returns that it changed: dropping the call midway, an error, or
    /// a model that gives up leave nothing behind.
    pub async fn request_change(&mut self, request: &str) -> Result<Change, EditorError> {
        let asked = format!("Change request: {request}");
        let (said, files) = self.answer_on_a_copy(Mode::Change, asked).await?;
        let changed = files != self.draft;
        if changed {
            self.draft = files;
            self.changes.push(said.clone());
        }
        Ok(Change { said, changed })
    }

    /// Answers a question about the tool as the draft has it. Nothing
    /// changes.
    pub async fn ask(&mut self, question: &str) -> Result<String, EditorError> {
        let asked = format!("Question: {question}");
        let (answered, _) = self.answer_on_a_copy(Mode::Question, asked).await?;
        Ok(answered)
    }

    /// Has the model answer a request on a copy of the draft, and remembers
    /// the exchange. Gives the answer and the copy as the request left it.
    async fn answer_on_a_copy(
        &mut self,
        mode: Mode,
        asked: String,
    ) -> Result<(String, ToolBundle), EditorError> {
        let mut draft = Draft {
            files: self.draft.clone(),
            checked: true,
        };
        let exchange = self.converse(mode, asked, &mut draft).await?;
        let answered = exchange.answered.clone();
        self.exchanges.push(exchange);
        Ok((answered, draft.files))
    }

    /// The conversation so far, for the model. A question gets every earlier
    /// request in short, so nothing in it names a tool the question is not
    /// offered. A change gets them whole, the oldest in short once together
    /// they weigh more than the budget.
    fn history(&self, mode: Mode) -> Vec<Message> {
        let weights: Vec<usize> = self
            .exchanges
            .iter()
            .map(|exchange| exchange.messages.iter().map(Message::weight).sum())
            .collect();
        let mut weight: usize = weights.iter().sum();
        let mut history = Vec::new();
        for (exchange, whole) in self.exchanges.iter().zip(weights) {
            if mode == Mode::Question || weight > HISTORY_BUDGET {
                history.extend(exchange.short());
                weight -= whole;
            } else {
                history.extend(exchange.messages.iter().cloned());
            }
        }
        history
    }

    async fn converse(
        &self,
        mode: Mode,
        asked: String,
        draft: &mut Draft,
    ) -> Result<Exchange, EditorError> {
        let specs = tools::specs(mode);
        let before = self.history(mode);
        let mut messages = before.clone();
        messages.push(Message::user(format!(
            "{asked}\n\nThe tool's files now:\n{}",
            tools::listing(&draft.files)
        )));
        for _ in 0..MAX_TURNS {
            let request = Request {
                system: INSTRUCTIONS,
                tools: &specs,
                messages: &messages,
            };
            let mut said = Message {
                role: Role::Assistant,
                content: self.model.respond(request).await?,
            };
            // A message must say something to be kept in a conversation.
            if said.content.is_empty() {
                said.content.push(Block::Text(NOTHING_SAID.to_string()));
            }
            let mut results = Vec::new();
            for block in &said.content {
                let Block::ToolUse { id, name, input } = block else {
                    continue;
                };
                let outcome = tools::run(name, input, draft, &self.running, mode).await;
                let is_error = outcome.is_err();
                results.push(Block::ToolResult {
                    tool_use_id: id.clone(),
                    content: outcome.unwrap_or_else(|why| why),
                    is_error,
                });
            }
            let answered = match said.text() {
                text if text.is_empty() => NOTHING_SAID.to_string(),
                text => text,
            };
            messages.push(said);
            if !results.is_empty() {
                messages.push(Message {
                    role: Role::User,
                    content: results,
                });
                continue;
            }
            // It says it is done. It is, once what it changed passes.
            if !draft.checked {
                let report = tools::check(&draft.files, &self.running).await;
                draft.checked = report.valid;
                if !report.valid {
                    messages.push(Message::user(format!(
                        "The check does not pass, so the person cannot see this change yet. Fix every problem and check again.\n{}",
                        tools::told(&report)
                    )));
                    continue;
                }
            }
            return Ok(Exchange {
                asked,
                messages: messages.split_off(before.len()),
                answered,
            });
        }
        Err(EditorError::TooManySteps)
    }
}

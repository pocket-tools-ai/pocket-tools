//! The conversation with the coding model: each request is handed to it
//! with what was said before, what it asks for is done to the attempt, and
//! it is told what came of it, until it answers in words.

use std::sync::Arc;

use crate::{
    EditorError,
    model::{Block, Message, Model, Request, Role},
    tools::{self, Attempt, Mode},
};

const INSTRUCTIONS: &str = include_str!("instructions.md");
/// How many times the model may answer within one request.
const MAX_TURNS: usize = 40;
/// Past this the oldest requests shrink to what was asked and answered. In
/// bytes of text: a few of them make a token.
const HISTORY_BUDGET: usize = 200_000;
/// Stands for the answer of a model that finished without a word.
const NOTHING_SAID: &str = "Done.";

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

pub(crate) struct Conversation {
    model: Arc<dyn Model>,
    /// Only the requests that finished: one dropped midway, or that failed,
    /// was never said.
    exchanges: Vec<Exchange>,
}

impl Conversation {
    pub(crate) fn with(model: Arc<dyn Model>) -> Self {
        Conversation {
            model,
            exchanges: Vec::new(),
        }
    }

    /// A question gets every earlier request in short, so nothing in it
    /// names a tool the question is not offered. A change gets them whole,
    /// the oldest in short once together they weigh more than the budget.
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

    /// Has the model answer `asked` by working on `attempt`, and remembers
    /// the exchange. A change is answered only once the attempt passes the
    /// check.
    pub(crate) async fn answer(
        &mut self,
        asked: String,
        attempt: &mut Attempt<'_>,
    ) -> Result<String, EditorError> {
        let specs = tools::specs(attempt.mode);
        let mut messages = self.history(attempt.mode);
        let said_before = messages.len();
        messages.push(Message::user(format!("{asked}{}", attempt.as_it_begins())));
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
                let outcome = attempt.run(name, input).await;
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
            if let Some(failing) = attempt.failing_check().await {
                messages.push(Message::user(format!(
                    "The check does not pass, so the person cannot see this change yet. Fix every problem and check again.\n{}",
                    failing.told()
                )));
                continue;
            }
            self.exchanges.push(Exchange {
                asked,
                messages: messages.split_off(said_before),
                answered: answered.clone(),
            });
            return Ok(answered);
        }
        Err(EditorError::TooManySteps)
    }
}

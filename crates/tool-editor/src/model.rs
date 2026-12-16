//! The coding model, as the agent sees it: a conversation goes in, the
//! model's next message comes out. Which model, and how it is reached, is
//! whoever implements `Model`'s to say. Everything here is written as the
//! Messages API has it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Message {
    pub role: Role,
    pub content: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text {
        text: String,
    },
    /// The model asks for one of the tools it was offered.
    ToolUse {
        id: String,
        name: String,
        #[serde(default)]
        input: Value,
    },
    /// What the tool answered.
    ToolResult {
        tool_use_id: String,
        content: String,
        is_error: bool,
    },
    /// Something of the model's own, such as its thinking: handed back as it
    /// came while the request it belongs to lasts.
    #[serde(untagged)]
    Opaque(Value),
}

impl Block {
    pub fn text(text: impl Into<String>) -> Self {
        Block::Text { text: text.into() }
    }
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Message {
            role: Role::User,
            content: vec![Block::text(text)],
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Message {
            role: Role::Assistant,
            content: vec![Block::text(text)],
        }
    }

    /// Everything it says in words.
    pub fn text(&self) -> String {
        let texts: Vec<&str> = self
            .content
            .iter()
            .filter_map(|block| match block {
                Block::Text { text } => Some(text.trim()),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect();
        texts.join("\n")
    }

    /// Roughly how much of the conversation it takes up.
    pub(crate) fn weight(&self) -> usize {
        self.content
            .iter()
            .map(|block| match block {
                Block::Text { text } => text.len(),
                Block::ToolUse { input, .. } => input.to_string().len(),
                Block::ToolResult { content, .. } => content.len(),
                Block::Opaque(value) => value.to_string().len(),
            })
            .sum()
    }
}

/// A tool the model may ask for.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// The JSON Schema of what it takes.
    pub input_schema: Value,
}

#[derive(Serialize)]
pub struct Request<'a> {
    pub system: &'a str,
    pub tools: &'a [ToolSpec],
    pub messages: &'a [Message],
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    #[error("the coding model could not be reached: {0}")]
    Unreachable(String),
    /// Nobody is signed in, or their session ran out. The interface knows
    /// it by this word.
    #[error("signed-out")]
    SignedOut,
    /// No plan pays for the call, or its credits are used up. The interface
    /// knows it by this word.
    #[error("unpaid")]
    Unpaid,
    #[error("the coding model refused ({status}): {message}")]
    Refused { status: u16, message: String },
    #[error("the coding model's answer was cut short")]
    CutShort,
    #[error("the coding model answered something unexpected: {0}")]
    Unexpected(String),
}

#[async_trait::async_trait]
pub trait Model: Send + Sync {
    /// The content of the model's next message.
    async fn respond(&self, request: Request<'_>) -> Result<Vec<Block>, ModelError>;
}

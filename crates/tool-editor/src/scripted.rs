//! A coding model for tests: it says what the test wrote for it, one message
//! per call, and then never answers.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
};

use serde_json::Value;

use crate::{Block, Message, Model, ModelError, Request};

/// What the model was sent on one call.
pub struct Sent {
    pub tools: Vec<&'static str>,
    pub messages: Vec<Message>,
}

#[derive(Default)]
pub struct Scripted {
    script: Mutex<VecDeque<Vec<Block>>>,
    sent: Mutex<Vec<Sent>>,
}

impl Scripted {
    pub fn saying(script: Vec<Vec<Block>>) -> Arc<Self> {
        let scripted = Scripted::default();
        scripted.then(script);
        Arc::new(scripted)
    }

    pub fn then(&self, more: Vec<Vec<Block>>) {
        self.script.lock().unwrap().extend(more);
    }

    pub fn sent(&self) -> MutexGuard<'_, Vec<Sent>> {
        self.sent.lock().unwrap()
    }
}

#[async_trait::async_trait]
impl Model for Scripted {
    async fn respond(&self, request: Request<'_>) -> Result<Vec<Block>, ModelError> {
        self.sent().push(Sent {
            tools: request.tools.iter().map(|tool| tool.name).collect(),
            messages: request.messages.to_vec(),
        });
        let next = self.script.lock().unwrap().pop_front();
        match next {
            Some(blocks) => Ok(blocks),
            None => std::future::pending().await,
        }
    }
}

pub fn asks(name: &str, input: Value) -> Vec<Block> {
    vec![Block::ToolUse {
        id: format!("call-{name}"),
        name: name.to_string(),
        input,
    }]
}

pub fn says(text: &str) -> Vec<Block> {
    vec![Block::Text(text.to_string())]
}

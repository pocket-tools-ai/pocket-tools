//! What the person's tools ask each other: which can answer, which the
//! person lets, and calls inside calls. See `docs/connections.md`.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures::future::{BoxFuture, join_all};
use serde::Serialize;
use serde_json::{Value, json};
use tool::{
    NetworkId, Tool,
    mcp::{Answer, Definition, Effect},
};
use tool_node::{CallFailed, CallsNobody, ToolCaller, Writes};

use super::{Tools, ToolsError, locked};
use crate::app_node::{Answerers, HowMany, PersonalOp, Question};

const MAX_DEPTH: usize = 5;
/// How long a tool has to answer, counting what it asks others and the time
/// its network takes to open.
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

/// Whose question it is, and among which tools it is asked.
pub struct CallingTool {
    pub tool: Arc<Tool>,
    /// Tools as the tool editor's draft has them, in place of the version
    /// this device runs.
    pub drafts: HashMap<NetworkId, Arc<Tool>>,
    pub writes: Writes,
}

/// What a page's question came to.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CallOutcome {
    Answered {
        value: Value,
    },
    /// The person has to choose who answers this question, asked by the
    /// page or by the code that was answering it. Nothing was done: the
    /// call can be made again.
    ChoiceNeeded {
        choice: Choice,
    },
    /// The person has to agree that `answering` does this now. Nothing was
    /// done yet.
    ConfirmationNeeded {
        title: String,
        answering: NetworkId,
    },
}

/// A question and who can answer it, as the person decides it.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub question: Question,
    pub asking_name: String,
    /// What is asked, in the words of whoever made the tools.
    pub title: String,
    pub effect: Effect,
    pub candidates: Vec<Candidate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub tool_id: NetworkId,
    pub decision: Decision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    Undecided,
    Chosen,
    TurnedDown,
}

impl Choice {
    /// A candidate nobody decided on, or none left of those chosen.
    fn is_needed(&self, saved: &Answerers) -> bool {
        let any = |decision| {
            self.candidates
                .iter()
                .any(|candidate| candidate.decision == decision)
        };
        let all_chosen_are_gone = !saved.chosen.is_empty() && !any(Decision::Chosen);
        any(Decision::Undecided) || (all_chosen_are_gone && !self.candidates.is_empty())
    }

    fn chosen(&self) -> impl Iterator<Item = NetworkId> {
        self.candidates
            .iter()
            .filter(|candidate| candidate.decision == Decision::Chosen)
            .map(|candidate| candidate.tool_id)
    }
}

fn decision(saved: &Answerers, tool_id: NetworkId) -> Decision {
    if saved.chosen.contains(&tool_id) {
        Decision::Chosen
    } else if saved.turned_down.contains(&tool_id) {
        Decision::TurnedDown
    } else {
        Decision::Undecided
    }
}

/// Why a question got no answer.
enum Unanswered {
    /// The person has something to say first.
    Waiting(Box<CallOutcome>),
    Failed(String),
}

impl From<CallOutcome> for Unanswered {
    fn from(waiting: CallOutcome) -> Self {
        Unanswered::Waiting(Box::new(waiting))
    }
}

impl From<ToolsError> for Unanswered {
    fn from(error: ToolsError) -> Self {
        Unanswered::Failed(error.to_string())
    }
}

fn failed<T>(why: impl Into<String>) -> Result<T, Unanswered> {
    Err(Unanswered::Failed(why.into()))
}

/// Who asks: the page, or the code of a tool that is answering.
struct Caller<'a> {
    tools: &'a Tools,
    calling: &'a CallingTool,
    tool: Arc<Tool>,
    /// The tools answering above this one, and it: empty for the page.
    answering: Vec<NetworkId>,
    /// The person agreed to what the page asks for, this once.
    confirmed: bool,
    /// What the person has to decide before the whole call can be answered.
    waiting: &'a Mutex<Option<Box<CallOutcome>>>,
}

impl Caller<'_> {
    async fn ask(&self, how_many: HowMany, name: &str, input: &Value) -> Result<Value, Unanswered> {
        let Some(definition) = self.tool.questions().get(name) else {
            return failed(format!(
                "the tool does not say it asks this: there is no consumed-mcp/{name}.json"
            ));
        };
        self.may_ask(definition, how_many)?;
        let question = Question {
            asking: self.tool.network_id(),
            definition: definition.hash,
            how_many,
        };
        let saved = self.tools.answerers(&question);
        let choice = self
            .tools
            .choice(
                &self.tool,
                definition,
                question,
                &saved,
                &self.calling.drafts,
            )
            .await;
        if choice.is_needed(&saved) {
            return Err(CallOutcome::ChoiceNeeded { choice }.into());
        }
        match how_many {
            HowMany::One => {
                let Some(answering) = choice.chosen().next() else {
                    return Ok(Value::Null);
                };
                let changes = definition.effect == Effect::Changes;
                if changes && self.calling.writes == Writes::Published && !self.confirmed {
                    return Err(CallOutcome::ConfirmationNeeded {
                        title: definition.title.clone(),
                        answering,
                    }
                    .into());
                }
                let tool = self.as_told(answering).await?;
                let output = self.answer(answering, definition, input).await?;
                Ok(json!({ "tool": tool, "output": output }))
            }
            HowMany::All => {
                let answers = choice.chosen().map(async |answering| {
                    let tool = self.as_told(answering).await?;
                    match self.answer(answering, definition, input).await {
                        Ok(output) => Ok(json!({ "tool": tool, "output": output })),
                        Err(Unanswered::Failed(error)) => {
                            Ok(json!({ "tool": tool, "error": error }))
                        }
                        Err(waiting) => Err(waiting),
                    }
                });
                let answers = join_all(answers).await;
                Ok(answers.into_iter().collect::<Result<_, _>>()?)
            }
        }
    }

    fn may_ask(&self, definition: &Definition, how_many: HowMany) -> Result<(), Unanswered> {
        if definition.effect != Effect::Reads {
            if !self.answering.is_empty() {
                return failed("only a tool's page can ask for something that writes");
            }
            if how_many == HowMany::All {
                return failed("something that writes is asked of one tool, with callOne");
            }
        }
        if self.answering.len() == MAX_DEPTH {
            return failed("too many tools ask each other for this");
        }
        Ok(())
    }

    /// What the code that asked is told of the tool that answers.
    async fn as_told(&self, answering: NetworkId) -> Result<Value, Unanswered> {
        let tool = self.tools.get(answering).await?;
        Ok(json!({ "id": answering, "name": tool.name() }))
    }

    /// The output of the tool that answers.
    async fn answer(
        &self,
        answering: NetworkId,
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, Unanswered> {
        // One waiting for itself would never answer.
        if self.answering.contains(&answering) {
            return failed("it is already answering what led to this");
        }
        let running = self.tools.get(answering).await?;
        let tool = self.calling.drafts.get(&answering).unwrap_or(&running);
        let Some(answer) = tool.answer_to(&definition.hash) else {
            return failed("it no longer answers this");
        };
        let caller = Caller {
            tool: tool.clone(),
            answering: [self.answering.as_slice(), &[answering]].concat(),
            confirmed: false,
            ..*self
        };
        let answering = self.tools.with_node(running.clone(), async |node| {
            node.answer_question(answer, input, &caller, self.calling.writes)
                .await
        });
        // One that writes is never left halfway.
        let answered = if definition.effect == Effect::Reads {
            match tokio::time::timeout(ANSWER_LIMIT, answering).await {
                Ok(answered) => answered,
                Err(_) => return failed("it took too long to answer"),
            }
        } else {
            answering.await
        };
        let answered = answered?;
        if let Some(waiting) = locked(self.waiting).take() {
            return Err(Unanswered::Waiting(waiting));
        }
        answered.or_else(|error| failed(error.to_string()))
    }

    async fn call_from_code(
        &self,
        how_many: HowMany,
        name: String,
        input: Value,
    ) -> Result<Value, CallFailed> {
        match self.ask(how_many, &name, &input).await {
            Ok(value) => Ok(value),
            Err(Unanswered::Failed(why)) => Err(CallFailed::Refused(why)),
            Err(Unanswered::Waiting(outcome)) => {
                locked(self.waiting).get_or_insert(outcome);
                Err(CallFailed::Waiting)
            }
        }
    }
}

impl ToolCaller for Caller<'_> {
    fn call_one(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, CallFailed>> {
        Box::pin(self.call_from_code(HowMany::One, name, input))
    }

    fn call_all(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, CallFailed>> {
        Box::pin(self.call_from_code(HowMany::All, name, input))
    }
}

impl Tools {
    /// Answers what a tool's page asks of the person's other tools.
    /// `confirmed` says the person agreed to it, for what asks each time.
    pub async fn call_other_tools(
        &self,
        calling: &CallingTool,
        how_many: HowMany,
        name: &str,
        input: &Value,
        confirmed: bool,
    ) -> Result<CallOutcome, ToolsError> {
        let page = Caller {
            tools: self,
            calling,
            tool: calling.tool.clone(),
            answering: Vec::new(),
            confirmed,
            waiting: &Mutex::default(),
        };
        match page.ask(how_many, name, input).await {
            Ok(value) => Ok(CallOutcome::Answered { value }),
            Err(Unanswered::Waiting(outcome)) => Ok(*outcome),
            Err(Unanswered::Failed(why)) => Err(ToolsError::Refused(why)),
        }
    }

    /// Runs `answer` in the tool as if another asked, from what no other
    /// tool answers, and drops what it would write.
    pub async fn try_answer(
        &self,
        tool_id: NetworkId,
        answer: &Answer,
        input: &Value,
    ) -> Result<Value, ToolsError> {
        let tool = self.get(tool_id).await?;
        let trying = self.with_node(tool, async |node| {
            node.answer_question(answer, input, &CallsNobody, Writes::OnlyChecked)
                .await
        });
        let answered = trying.await?;
        answered.map_err(|error| ToolsError::Refused(error.to_string()))
    }

    /// What the person has decided of who answers this tool.
    pub async fn choices(&self, tool_id: NetworkId) -> Result<Vec<Choice>, ToolsError> {
        let tool = self.get(tool_id).await?;
        let saved = self.node.personal().borrow().answerers.clone();
        let no_drafts = HashMap::new();
        let mut choices = Vec::new();
        for definition in tool.questions().values() {
            for how_many in [HowMany::One, HowMany::All] {
                let question = Question {
                    asking: tool_id,
                    definition: definition.hash,
                    how_many,
                };
                if let Some(saved) = saved.get(&question) {
                    let choice = self.choice(&tool, definition, question, saved, &no_drafts);
                    choices.push(choice.await);
                }
            }
        }
        Ok(choices)
    }

    pub async fn set_answerers(
        &self,
        question: Question,
        answerers: Answerers,
    ) -> Result<(), ToolsError> {
        let chosen = PersonalOp::SetAnswerers {
            question,
            answerers,
        };
        Ok(self.node.publish(chosen).await?)
    }

    fn answerers(&self, question: &Question) -> Answerers {
        let personal = self.node.personal();
        let saved = personal.borrow().answerers.get(question).cloned();
        saved.unwrap_or_default()
    }

    async fn choice(
        &self,
        asking: &Tool,
        definition: &Definition,
        question: Question,
        saved: &Answerers,
        drafts: &HashMap<NetworkId, Arc<Tool>>,
    ) -> Choice {
        let mut candidates = Vec::new();
        for record in self.recorded() {
            let tool_id = record.network_id;
            if tool_id == question.asking {
                continue;
            }
            let tool = match drafts.get(&tool_id) {
                Some(draft) => Ok(draft.clone()),
                None => self.get(tool_id).await,
            };
            // One whose files no longer make a tool answers nothing.
            if tool.is_ok_and(|tool| tool.answer_to(&definition.hash).is_some()) {
                candidates.push(Candidate {
                    tool_id,
                    decision: decision(saved, tool_id),
                });
            }
        }
        Choice {
            question,
            asking_name: asking.name().to_string(),
            title: definition.title.clone(),
            effect: definition.effect,
            candidates,
        }
    }
}

#[cfg(test)]
mod tests;

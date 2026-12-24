//! A bridged call: one of the person's tools calls another, through the
//! app. Which may, and which does when only one should, is the person's to
//! say. See `docs/bridged-calls.md`.

use std::{collections::HashMap, sync::Arc, time::Duration};

use futures::future::BoxFuture;
use serde::Serialize;
use serde_json::{Value, json};
use tool::{
    DefinitionHash, NetworkId, Tool,
    mcp::{Definition, Effect, ExposedDefinition},
};
use tool_node::{BridgedCalls, Writes};

use super::{Tools, ToolsError};
use crate::app_node::{BridgedCall, DecidedTargets, Permission, PersonalOp};

const MAX_DEPTH: usize = 5;
/// How long a tool that only reads has to answer, with the time its network
/// takes to open. Two that wait for each other's would wait for ever.
const ANSWER_LIMIT: Duration = Duration::from_secs(30);

/// What only the person can say, in the middle of a call.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PersonQuestion {
    /// Which tools may answer. Said with `set_bridged_call_targets`, before
    /// saying yes.
    ChooseTargets { choice: TargetChoice },
    /// Whether `target` may do this now.
    ConfirmChange { title: String, target: NetworkId },
}

/// Who can answer a definition that `caller` calls, and what the person has
/// said of each.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TargetChoice {
    pub caller: NetworkId,
    /// One being made in the tool editor is not among the installed.
    pub caller_name: String,
    pub definition: DefinitionHash,
    pub title: String,
    pub effect: Effect,
    pub targets: Vec<PossibleTarget>,
    /// `callOne`: of those granted, only the preferred answers.
    pub only_one: bool,
    /// It may be gone since.
    pub preferred: Option<NetworkId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PossibleTarget {
    pub tool_id: NetworkId,
    /// None until the person decides.
    pub permission: Option<Permission>,
}

/// Whoever is looking at the tool that calls.
pub trait Person: Send + Sync {
    /// Whether they said yes: closing it without deciding is a no.
    fn ask(&self, question: PersonQuestion) -> BoxFuture<'_, bool>;
}

/// A tool as it calls the others: from its page, or from the code of a
/// definition as it answers another call.
#[derive(Clone)]
pub struct Caller {
    tools: Tools,
    tool: Arc<Tool>,
    /// None if nobody is looking: only what is granted already answers.
    person: Option<Arc<dyn Person>>,
    /// Tools as the tool editor's draft has them, in place of the version
    /// this device runs.
    drafts: Arc<HashMap<NetworkId, Arc<Tool>>>,
    writes: Writes,
    /// The tools that are answering down to this one: none for a page.
    answering: Vec<NetworkId>,
}

impl Caller {
    pub fn page(tools: &Tools, tool: Arc<Tool>, person: Arc<dyn Person>) -> Self {
        Caller {
            tools: tools.clone(),
            tool,
            person: Some(person),
            drafts: Arc::default(),
            writes: Writes::Published,
            answering: Vec::new(),
        }
    }

    /// The page of a draft in the tool editor: it calls the person's real
    /// tools, and nothing is written.
    pub fn draft_page(
        tools: &Tools,
        tool: Arc<Tool>,
        person: Option<Arc<dyn Person>>,
        drafts: HashMap<NetworkId, Arc<Tool>>,
    ) -> Self {
        Caller {
            tools: tools.clone(),
            tool,
            person,
            drafts: Arc::new(drafts),
            writes: Writes::OnlyChecked,
            answering: Vec::new(),
        }
    }

    pub async fn call_one(&self, name: &str, input: &Value) -> Result<Value, String> {
        let definition = self.consumed(name)?;
        let choice = self.choice_once_decided(definition, true).await;
        let Some(target) = choice.and_then(|choice| choice.only_target()) else {
            return Err("no other tool answers this".into());
        };
        if definition.effect == Effect::Changes && self.writes == Writes::Published {
            self.confirm(definition, target).await?;
        }
        let tool = self.tool_info(target).await?;
        let output = self.bridge(target, definition, input).await?;
        Ok(json!({ "tool": tool, "output": output }))
    }

    pub async fn call_all(&self, name: &str, input: &Value) -> Result<Value, String> {
        let definition = self.consumed(name)?;
        if definition.effect != Effect::Reads {
            return Err("what writes is called on one tool, with callOne".into());
        }
        let choice = self.choice_once_decided(definition, false).await;
        let mut answers = Vec::new();
        for target in choice.iter().flat_map(TargetChoice::granted) {
            let tool = self.tool_info(target).await?;
            answers.push(match self.bridge(target, definition, input).await {
                Ok(output) => json!({ "tool": tool, "output": output }),
                Err(error) => json!({ "tool": tool, "error": error }),
            });
        }
        Ok(json!(answers))
    }

    fn consumed(&self, name: &str) -> Result<&Definition, String> {
        let Some(definition) = self.tool.consumed().get(name) else {
            return Err(format!("there is no consumed-mcp/{name}.json"));
        };
        if definition.effect != Effect::Reads && !self.answering.is_empty() {
            return Err("only a tool's page can call what writes".into());
        }
        if self.answering.len() == MAX_DEPTH {
            return Err("too many tools call each other for this".into());
        }
        Ok(definition)
    }

    /// The choice as the person leaves it, asked first if there is something
    /// to decide; none if they close it without deciding. One question at a
    /// time: what they say to one may settle the next.
    async fn choice_once_decided(
        &self,
        definition: &Definition,
        only_one: bool,
    ) -> Option<TargetChoice> {
        let choice = self.choice(definition, only_one).await;
        let person = match &self.person {
            Some(person) if self.tools.is_undecided(&choice) => person,
            _ => return Some(choice),
        };
        let _asking = self.tools.asking_person.lock().await;
        let choice = self.choice(definition, only_one).await;
        if !self.tools.is_undecided(&choice) {
            return Some(choice);
        }
        if !person.ask(PersonQuestion::ChooseTargets { choice }).await {
            return None;
        }
        Some(self.choice(definition, only_one).await)
    }

    async fn choice(&self, definition: &Definition, only_one: bool) -> TargetChoice {
        let tools = &self.tools;
        tools
            .target_choice(&self.tool, definition, only_one, &self.drafts)
            .await
    }

    async fn confirm(&self, definition: &Definition, target: NetworkId) -> Result<(), String> {
        let question = PersonQuestion::ConfirmChange {
            title: definition.title.clone(),
            target,
        };
        let _asking = self.tools.asking_person.lock().await;
        match &self.person {
            Some(person) if person.ask(question).await => Ok(()),
            _ => Err("the person did not allow it".into()),
        }
    }

    /// What the caller hears of the tool that answers.
    async fn tool_info(&self, target: NetworkId) -> Result<Value, String> {
        let tool = self.tools.get(target).await.map_err(as_text)?;
        Ok(json!({ "id": target, "name": tool.name() }))
    }

    /// Has `target` answer, and gives its output.
    async fn bridge(
        &self,
        target: NetworkId,
        definition: &Definition,
        input: &Value,
    ) -> Result<Value, String> {
        // One waiting for itself would never answer.
        if self.answering.contains(&target) {
            return Err("it is already answering what led to this".into());
        }
        let running = self.tools.get(target).await.map_err(as_text)?;
        let tool = self.drafts.get(&target).unwrap_or(&running).clone();
        let Some(exposed) = tool.exposed_definition(&definition.hash) else {
            return Err("it no longer answers this".into());
        };
        let its_own_calls = Caller {
            tool: tool.clone(),
            answering: [self.answering.as_slice(), &[target]].concat(),
            ..self.clone()
        };
        let answering = self.tools.with_node(running, async |node| {
            node.answer_bridged_call(exposed, input, &its_own_calls, self.writes)
                .await
        });
        // One that writes is never left halfway.
        let answered = if definition.effect == Effect::Reads {
            let answered = tokio::time::timeout(ANSWER_LIMIT, answering).await;
            answered.map_err(|_| "it took too long to answer")?
        } else {
            answering.await
        };
        answered.map_err(as_text)?.map_err(as_text)
    }
}

fn as_text(error: impl std::error::Error) -> String {
    error.to_string()
}

impl BridgedCalls for Caller {
    fn call_one(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, String>> {
        Box::pin(async move { Caller::call_one(self, &name, &input).await })
    }

    fn call_all(&self, name: String, input: Value) -> BoxFuture<'_, Result<Value, String>> {
        Box::pin(async move { Caller::call_all(self, &name, &input).await })
    }
}

impl TargetChoice {
    fn granted(&self) -> impl Iterator<Item = NetworkId> {
        let granted = |target: &&PossibleTarget| target.permission == Some(Permission::Granted);
        let targets = self.targets.iter().filter(granted);
        targets.map(|target| target.tool_id)
    }

    /// The one that answers when only one should, if that is settled: when
    /// the preferred can't any more, no other takes its place unasked.
    fn only_target(&self) -> Option<NetworkId> {
        let granted: Vec<NetworkId> = self.granted().collect();
        match self.preferred {
            Some(preferred) => granted.contains(&preferred).then_some(preferred),
            None if granted.len() == 1 => Some(granted[0]),
            None => None,
        }
    }
}

impl Tools {
    /// Whether there is something for the person to decide: a target they
    /// said nothing of, which of those granted answers, or who does now that
    /// all they granted are gone.
    fn is_undecided(&self, choice: &TargetChoice) -> bool {
        let TargetChoice { targets, .. } = choice;
        if targets.is_empty() {
            return false;
        }
        if targets.iter().any(|target| target.permission.is_none()) {
            return true;
        }
        if choice.granted().next().is_some() {
            return choice.only_one && choice.only_target().is_none();
        }
        let decided = self.decided_targets(choice.caller, choice.definition);
        decided.granted().next().is_some()
    }

    fn decided_targets(&self, caller: NetworkId, definition: DefinitionHash) -> DecidedTargets {
        let personal = self.node.personal();
        let decided = personal
            .borrow()
            .decided_targets
            .get(&(caller, definition))
            .cloned();
        decided.unwrap_or_default()
    }

    async fn target_choice(
        &self,
        caller: &Tool,
        definition: &Definition,
        only_one: bool,
        drafts: &HashMap<NetworkId, Arc<Tool>>,
    ) -> TargetChoice {
        let caller_id = caller.network_id();
        let decided = self.decided_targets(caller_id, definition.hash);
        let mut targets = Vec::new();
        for record in self.recorded() {
            let tool_id = record.network_id;
            if tool_id == caller_id {
                continue;
            }
            let tool = match drafts.get(&tool_id) {
                Some(draft) => Ok(draft.clone()),
                None => self.get(tool_id).await,
            };
            // One whose files no longer make a tool exposes nothing.
            if tool.is_ok_and(|tool| tool.exposed_definition(&definition.hash).is_some()) {
                targets.push(PossibleTarget {
                    tool_id,
                    permission: decided.permissions.get(&tool_id).copied(),
                });
            }
        }
        TargetChoice {
            caller: caller_id,
            caller_name: caller.name().to_string(),
            definition: definition.hash,
            title: definition.title.clone(),
            effect: definition.effect,
            targets,
            only_one,
            preferred: decided.preferred,
        }
    }

    /// Runs `definition`, which `tool` exposes in a draft, on the data of
    /// the tool on this device, and drops what it would write.
    pub async fn try_definition(
        &self,
        tool: &Arc<Tool>,
        definition: &ExposedDefinition,
        input: &Value,
    ) -> Result<Value, ToolsError> {
        let running = self.get(tool.network_id()).await?;
        let its_own_calls = Caller::draft_page(self, tool.clone(), None, HashMap::new());
        let trying = self.with_node(running, async |node| {
            node.answer_bridged_call(definition, input, &its_own_calls, Writes::OnlyChecked)
                .await
        });
        Ok(trying.await??)
    }

    /// Each definition the tool consumes of which the person has said
    /// something.
    pub async fn target_choices(
        &self,
        tool_id: NetworkId,
    ) -> Result<Vec<TargetChoice>, ToolsError> {
        let tool = self.get(tool_id).await?;
        let no_drafts = HashMap::new();
        let mut choices = Vec::new();
        for definition in tool.consumed().values() {
            let decided = self.decided_targets(tool_id, definition.hash);
            if decided.permissions.is_empty() {
                continue;
            }
            let only_one = decided.preferred.is_some();
            let choice = self.target_choice(&tool, definition, only_one, &no_drafts);
            choices.push(choice.await);
        }
        Ok(choices)
    }

    /// Keeps what the person chose among the targets they were shown.
    pub async fn set_bridged_call_targets(
        &self,
        caller: NetworkId,
        definition: DefinitionHash,
        only_one: bool,
        chosen: Vec<NetworkId>,
        not_chosen: Vec<NetworkId>,
    ) -> Result<(), ToolsError> {
        let decided = self.decided_targets(caller, definition);
        let granted: Vec<_> = decided.granted().collect();
        let denied = if chosen.is_empty() {
            // Also those gone, or they would be asked about again.
            [not_chosen, granted].concat()
        } else if only_one {
            // Choosing which answers takes no permission from another.
            let undecided = not_chosen.into_iter();
            undecided.filter(|it| !granted.contains(it)).collect()
        } else {
            not_chosen
        };
        let call = |target| BridgedCall {
            caller,
            definition,
            target,
        };
        for target in denied {
            self.node
                .publish(PersonalOp::DenyBridgedCallPermission(call(target)))
                .await?;
        }
        for target in chosen {
            self.node
                .publish(PersonalOp::GrantBridgedCallPermission(call(target)))
                .await?;
            if only_one {
                self.node
                    .publish(PersonalOp::SetPreferredBridgedCallTarget(call(target)))
                    .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

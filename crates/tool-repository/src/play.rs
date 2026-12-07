use std::collections::HashSet;

use sandbox::Sandbox;
use schema::SchemaValidator;
use serde::Deserialize;
use serde_json::{Map, Value};
use tool::{OpRules, OpTypeLookup, Tool};

use crate::{
    checks::CHECKS_FILE,
    judge::{self, Accepted},
};

/// One operation of `checks.json`: written after every step accepted before
/// it, and expected to be accepted unless it says `"refused": true`. Its
/// `name` is also its hash, so later payloads refer to it by name.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    name: Option<String>,
    author: Option<String>,
    #[serde(rename = "type")]
    op_type: String,
    #[serde(default)]
    payload: Value,
    #[serde(default)]
    refused: bool,
}

/// Plays `checks.json`, which says what this tool means each rule to accept
/// and refuse. Each step that goes the other way is a problem.
pub fn problems(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
) -> Vec<String> {
    let checks: Map<String, Value> = match serde_json::from_slice(&tool.files()[CHECKS_FILE]) {
        Ok(checks) => checks,
        Err(error) => {
            return vec![format!(
                "{CHECKS_FILE} must be an object with a list of steps for each topic type: {error}"
            )];
        }
    };
    let mut problems = Vec::new();
    for (topic_type, steps) in &checks {
        match serde_json::from_value::<Vec<Step>>(steps.clone()) {
            Ok(steps) => problems.extend(play_topic(tool, validator, sandbox, topic_type, &steps)),
            Err(error) => problems.push(format!("{CHECKS_FILE}: {topic_type}: {error}")),
        }
    }
    problems
}

fn play_topic(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    topic_type: &str,
    steps: &[Step],
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut accepted = Accepted::default();
    let mut names = HashSet::new();
    for (index, step) in steps.iter().enumerate() {
        let author = step.author.as_deref().unwrap_or("someone");
        let at = format!(
            "{CHECKS_FILE}, {topic_type} step {} ({} by {author})",
            index + 1,
            step.op_type
        );
        let Some((schema, validate_source)) = rules(tool, topic_type, &step.op_type) else {
            problems.push(format!(
                "{at}: topic type {topic_type} has no operation type {} with rules of its own",
                step.op_type
            ));
            continue;
        };
        if let Some(name) = &step.name
            && !names.insert(name.clone())
        {
            problems.push(format!("{at}: another step is already called {name}"));
            continue;
        }
        let hash = step
            .name
            .clone()
            .unwrap_or_else(|| format!("step-{}", index + 1));
        let op = judge::op(
            &hash,
            author,
            (index as u64 + 1) * 1000,
            &step.op_type,
            &step.payload,
        );
        let outcome = judge::judge(validator, sandbox, schema, validate_source, &op, &accepted);
        match (outcome, step.refused) {
            (Ok(()), false) => accepted.push(op),
            (Ok(()), true) => {
                problems.push(format!("{at} should be refused, but the rules accept it"))
            }
            (Err(refusal), false) => {
                problems.push(format!("{at} should be accepted, but {refusal}"))
            }
            (Err(_), true) => {}
        }
    }
    problems
}

fn rules<'a>(tool: &'a Tool, topic_type: &str, op_type: &str) -> Option<(&'a Value, &'a str)> {
    let Ok(OpTypeLookup::DefinedByTool(declared)) = tool.op_type(topic_type, op_type) else {
        return None;
    };
    match &declared.rules {
        OpRules::DefinedByTool {
            schema,
            validate_source,
        } => Some((schema, validate_source)),
        OpRules::GroupManagement => None,
    }
}

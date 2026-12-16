use std::collections::HashMap;

use crate::{
    Author, OpHash, OpRules, OpType, OpTypeLookup, Playground, Problem, ProblemKind, Tool,
    WrittenOp,
};
use serde::Deserialize;
use serde_json::{Map, Value};

pub const SCENARIOS_FILE: &str = "scenarios.json";

fn problem(kind: impl FnOnce(String) -> ProblemKind, message: String) -> Problem {
    Problem {
        file: SCENARIOS_FILE.to_string(),
        kind: kind(message),
    }
}

// Each step runs validate.js once; past this, scenarios.json would keep a server
// or phone checking for long.
const MAX_STEPS: usize = 500;

/// One operation of `scenarios.json`: arriving after every step before it,
/// and expected to be accepted unless it says `"refused": true`. Its `name`
/// stands for its hash: wherever the payload of a later step holds that
/// name, the rules are given the hash, and a step naming one that was
/// refused is refused too. Its `author` is a plain word too, which the
/// rules see as the made-up key of whoever goes by it.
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

impl Tool {
    /// Plays the tool's `scenarios.json`, which says what it means each rule
    /// to accept and refuse, if it has one. Each step that goes the other way
    /// is a problem: rules that run but don't do what the tool says are as
    /// broken. It is a check on a draft while it is written and on a tool
    /// before it is installed, not on every tool a device runs: a device
    /// judges operations by the rules alone.
    pub fn check_scenarios(&self) -> Vec<Problem> {
        play(self)
    }
}

fn play(tool: &Tool) -> Vec<Problem> {
    let Some(file) = tool.files().get(SCENARIOS_FILE) else {
        return Vec::new();
    };
    let checks: Map<String, Value> = match serde_json::from_slice(file) {
        Ok(checks) => checks,
        Err(error) => {
            return vec![problem(
                ProblemKind::InvalidScenarios,
                format!("must be an object with a list of steps for each topic type: {error}"),
            )];
        }
    };
    let steps: usize = checks
        .values()
        .filter_map(Value::as_array)
        .map(Vec::len)
        .sum();
    if steps > MAX_STEPS {
        return vec![problem(
            ProblemKind::InvalidScenarios,
            format!("has {steps} steps; up to {MAX_STEPS} are played"),
        )];
    }
    let mut problems = Vec::new();
    for (topic_type, steps) in &checks {
        match serde_json::from_value::<Vec<Step>>(steps.clone()) {
            Ok(steps) => problems.extend(play_topic(tool, topic_type, &steps)),
            Err(error) => problems.push(problem(
                ProblemKind::InvalidScenarios,
                format!("{topic_type}: {error}"),
            )),
        }
    }
    problems
}

fn play_topic(tool: &Tool, topic_type: &str, steps: &[Step]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut playground = Playground::new(tool, topic_type);
    let mut hash_by_name: HashMap<String, OpHash> = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        let author = step.author.as_deref().unwrap_or("someone");
        let at = format!(
            "{topic_type} step {} ({} by {author})",
            index + 1,
            step.op_type
        );
        if !has_own_rules(tool, topic_type, &step.op_type) {
            problems.push(problem(
                ProblemKind::ScenarioUnknownOpType,
                format!(
                    "{at}: topic type {topic_type} has no operation type {} with rules of its own",
                    step.op_type
                ),
            ));
            continue;
        }
        if let Some(name) = &step.name
            && hash_by_name.contains_key(name)
        {
            problems.push(problem(
                ProblemKind::ScenarioNameTaken,
                format!("{at}: another step is already called {name}"),
            ));
            continue;
        }
        let hash = match &step.name {
            Some(name) => OpHash::of(name.as_bytes()),
            // Its place among the steps, which the hash of no name is.
            None => OpHash::from(place_as_hash(index + 1)),
        };
        let op = WrittenOp {
            author: Author::stand_in(author),
            op_type: step.op_type.clone(),
            payload: naming_hashes(&step.payload, &hash_by_name),
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        };
        // From the next step on: no operation refers to itself.
        if let Some(name) = &step.name {
            hash_by_name.insert(name.clone(), hash);
        }
        match (playground.validate(&op), step.refused) {
            (Ok(Ok(())), false) => playground.keep(hash, op),
            (Ok(Ok(())), true) => {
                playground.refuse(hash);
                problems.push(problem(
                    ProblemKind::ScenarioAccepted,
                    format!("{at} should be refused, but the rules accept it"),
                ));
            }
            (Ok(Err(refusal)), refused) => {
                playground.refuse(hash);
                if !refused {
                    problems.push(problem(
                        ProblemKind::ScenarioRefused,
                        format!("{at} should be accepted, but {refusal}"),
                    ));
                }
            }
            // A device holds it until that operation arrives, which none
            // of these steps writes.
            (Err(missing), false) => problems.push(problem(
                ProblemKind::ScenarioRefused,
                format!("{at} should be accepted, but {missing}: no earlier step wrote it"),
            )),
            (Err(_), true) => {}
        }
    }
    problems
}

fn place_as_hash(place: usize) -> [u8; 32] {
    let mut bytes = [0; 32];
    bytes[24..].copy_from_slice(&(place as u64).to_be_bytes());
    bytes
}

/// The payload as the rules get it: each text that is the name of an earlier
/// step replaced by that step's hash, as it would be written in the app.
fn naming_hashes(payload: &Value, hash_by_name: &HashMap<String, OpHash>) -> Value {
    match payload {
        Value::String(text) => match hash_by_name.get(text) {
            Some(hash) => Value::String(hash.to_string()),
            None => payload.clone(),
        },
        Value::Array(items) => items
            .iter()
            .map(|item| naming_hashes(item, hash_by_name))
            .collect(),
        Value::Object(fields) => fields
            .iter()
            .map(|(field, value)| (field.clone(), naming_hashes(value, hash_by_name)))
            .collect::<Map<String, Value>>()
            .into(),
        _ => payload.clone(),
    }
}

fn has_own_rules(tool: &Tool, topic_type: &str, op_type: &str) -> bool {
    matches!(
        tool.op_type(&tool.rules_hash(), topic_type, op_type),
        Ok(OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { .. },
            ..
        }))
    )
}

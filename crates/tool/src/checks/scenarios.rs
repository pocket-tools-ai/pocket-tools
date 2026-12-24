use std::collections::{BTreeMap, HashMap};

use crate::{
    Author, OpHash, OpTypeLookup, Playground, Problem, ProblemKind, Tool, WrittenOp,
    bundle::layout::SCENARIOS_PATH,
};
use serde::Deserialize;
use serde_json::{Map, Value};

// Each step runs validate.js once; past this, scenarios.json would keep a server
// or phone checking for long.
const MAX_STEPS: usize = 500;

/// One operation of `scenarios.json`: arriving after every step before it,
/// and expected to be accepted unless it says `"refused": true`. Its `name`
/// stands for its hash: wherever the payload of a later step holds
/// `{ "$step": name }`, the rules are given the hash, and a step naming one
/// that was refused is refused too. Its `author` is a plain word too, which
/// the rules see as the made-up key of whoever goes by it.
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
        self.play_scenarios().problems
    }

    /// What its scenarios write that the rules accept, oldest first, by
    /// topic type: made-up data to see the tool with.
    pub fn scenario_operations(&self) -> BTreeMap<String, Vec<(OpHash, WrittenOp)>> {
        self.play_scenarios().accepted
    }

    fn play_scenarios(&self) -> Played {
        let mut played = Played::default();
        let Some(file) = self.bundle().scenarios() else {
            return played;
        };
        let invalid = |why| Problem::new(SCENARIOS_PATH, ProblemKind::InvalidScenarios(why));
        let checks: Map<String, Value> = match serde_json::from_slice(file) {
            Ok(checks) => checks,
            Err(error) => {
                played.problems.push(invalid(format!(
                    "must be an object with a list of steps for each topic type: {error}"
                )));
                return played;
            }
        };
        let steps: usize = checks
            .values()
            .filter_map(Value::as_array)
            .map(Vec::len)
            .sum();
        if steps > MAX_STEPS {
            played.problems.push(invalid(format!(
                "has {steps} steps; up to {MAX_STEPS} are played"
            )));
            return played;
        }
        for (topic_type, steps) in checks {
            match serde_json::from_value::<Vec<Step>>(steps) {
                Ok(steps) => {
                    let (accepted, problems) = play_topic(self, &topic_type, &steps);
                    played.accepted.insert(topic_type, accepted);
                    played.problems.extend(problems);
                }
                Err(error) => played
                    .problems
                    .push(invalid(format!("{topic_type}: {error}"))),
            }
        }
        played
    }
}

#[derive(Default)]
struct Played {
    accepted: BTreeMap<String, Vec<(OpHash, WrittenOp)>>,
    problems: Vec<Problem>,
}

fn play_topic(
    tool: &Tool,
    topic_type: &str,
    steps: &[Step],
) -> (Vec<(OpHash, WrittenOp)>, Vec<Problem>) {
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
            problems.push(Problem::new(
                SCENARIOS_PATH,
                ProblemKind::ScenarioUnknownOpType(format!(
                    "{at}: topic type {topic_type} has no operation type {} with rules of its own",
                    step.op_type
                )),
            ));
            continue;
        }
        if let Some(name) = &step.name
            && hash_by_name.contains_key(name)
        {
            problems.push(Problem::new(
                SCENARIOS_PATH,
                ProblemKind::ScenarioNameTaken(format!(
                    "{at}: another step is already called {name}"
                )),
            ));
            continue;
        }
        let hash = match &step.name {
            Some(name) => OpHash::of(format!("{topic_type} step {name:?}").as_bytes()),
            None => OpHash::of(format!("{topic_type} step {index}").as_bytes()),
        };
        let payload = match naming_hashes(&step.payload, &hash_by_name) {
            Ok(payload) => payload,
            Err(UnknownStep(name)) => {
                problems.push(Problem::new(
                    SCENARIOS_PATH,
                    ProblemKind::InvalidScenarios(format!(
                        "{at}: no earlier step is called {name}"
                    )),
                ));
                continue;
            }
        };
        let op = WrittenOp {
            author: Author::stand_in(author),
            op_type: step.op_type.clone(),
            payload,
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
                problems.push(Problem::new(
                    SCENARIOS_PATH,
                    ProblemKind::ScenarioAccepted(format!(
                        "{at} should be refused, but the rules accept it"
                    )),
                ));
            }
            (Ok(Err(refusal)), refused) => {
                playground.refuse(hash);
                if !refused {
                    problems.push(Problem::new(
                        SCENARIOS_PATH,
                        ProblemKind::ScenarioRefused(format!(
                            "{at} should be accepted, but {refusal}"
                        )),
                    ));
                }
            }
            // A device holds it until that operation arrives, which none
            // of these steps writes.
            (Err(missing), false) => problems.push(Problem::new(
                SCENARIOS_PATH,
                ProblemKind::ScenarioRefused(format!(
                    "{at} should be accepted, but {missing}: no earlier step wrote it"
                )),
            )),
            // Never accepted, as it says: what names it is refused, as it
            // would be on a device where it never got a verdict either.
            (Err(_), true) => playground.refuse(hash),
        }
    }
    (playground.ops().to_vec(), problems)
}

struct UnknownStep(String);

/// The payload as the rules get it: each `{ "$step": name }` replaced by the
/// hash of the earlier step with that name, as it would be written in the
/// app. Any other text stays as it is, whatever it says.
fn naming_hashes(
    payload: &Value,
    hash_by_name: &HashMap<String, OpHash>,
) -> Result<Value, UnknownStep> {
    Ok(match payload {
        Value::Object(fields) => match step_named(fields) {
            Some(name) => {
                let hash = hash_by_name
                    .get(name)
                    .ok_or_else(|| UnknownStep(name.to_string()))?;
                Value::String(hash.to_string())
            }
            None => fields
                .iter()
                .map(|(field, value)| Ok((field.clone(), naming_hashes(value, hash_by_name)?)))
                .collect::<Result<Map<String, Value>, _>>()?
                .into(),
        },
        Value::Array(items) => items
            .iter()
            .map(|item| naming_hashes(item, hash_by_name))
            .collect::<Result<_, _>>()?,
        _ => payload.clone(),
    })
}

fn step_named(fields: &Map<String, Value>) -> Option<&str> {
    match (fields.len(), fields.get(STEP_REFERENCE)) {
        (1, Some(Value::String(name))) => Some(name),
        _ => None,
    }
}

const STEP_REFERENCE: &str = "$step";

fn has_own_rules(tool: &Tool, topic_type: &str, op_type: &str) -> bool {
    matches!(
        tool.op_type(&tool.rules_hash(), topic_type, op_type),
        Ok(OpTypeLookup::DefinedByTool(_))
    )
}

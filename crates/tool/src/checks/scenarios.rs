use std::collections::{BTreeMap, HashMap};

use crate::{
    Author, InMemoryTopic, OpHash, OpTypeLookup, Problem, ProblemKind, Tool, WrittenOp,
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
        let scenarios = match self.scenarios() {
            Ok(scenarios) => scenarios,
            Err(problem) => return vec![problem],
        };
        let play =
            |(topic_type, steps): (&String, &Vec<Step>)| play_topic(self, topic_type, steps).1;
        scenarios.iter().flat_map(play).collect()
    }

    /// The operations its scenarios write and the rules accept, oldest
    /// first, by topic type: made-up data to see the tool with.
    pub fn scenario_operations(&self) -> BTreeMap<String, Vec<(OpHash, WrittenOp)>> {
        let scenarios = self.scenarios().unwrap_or_default();
        let operations = scenarios.into_iter().map(|(topic_type, steps)| {
            let (topic, _) = play_topic(self, &topic_type, &steps);
            let accepted = topic.ops().to_vec();
            (topic_type, accepted)
        });
        operations.collect()
    }

    /// The steps of `scenarios.json`, by topic type: none if it has no such
    /// file.
    fn scenarios(&self) -> Result<BTreeMap<String, Vec<Step>>, Problem> {
        let invalid = |why| Problem::new(SCENARIOS_PATH, ProblemKind::InvalidScenarios(why));
        let Some(file) = self.bundle().scenarios() else {
            return Ok(BTreeMap::new());
        };
        let scenarios: Map<String, Value> = serde_json::from_slice(file).map_err(|error| {
            invalid(format!(
                "must be an object with a list of steps for each topic type: {error}"
            ))
        })?;
        let steps: usize = scenarios
            .values()
            .filter_map(Value::as_array)
            .map(Vec::len)
            .sum();
        if steps > MAX_STEPS {
            return Err(invalid(format!(
                "has {steps} steps; up to {MAX_STEPS} are played"
            )));
        }
        let steps_of_each = scenarios.into_iter().map(|(topic_type, steps)| {
            let steps = serde_json::from_value(steps)
                .map_err(|error| invalid(format!("{topic_type}: {error}")))?;
            Ok((topic_type, steps))
        });
        steps_of_each.collect()
    }
}

/// The topic once every step has arrived, and each step that went the other
/// way.
fn play_topic<'a>(
    tool: &'a Tool,
    topic_type: &str,
    steps: &[Step],
) -> (InMemoryTopic<'a>, Vec<Problem>) {
    let mut problems = Vec::new();
    let mut in_memory_topic = InMemoryTopic::new(tool, topic_type);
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
        let payload = match replace_step_names_with_hashes(&step.payload, &hash_by_name) {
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
            author: Author::fictional(author),
            op_type: step.op_type.clone(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        };
        // From the next step on: no operation refers to itself.
        if let Some(name) = &step.name {
            hash_by_name.insert(name.clone(), hash);
        }
        match (in_memory_topic.validate(&op), step.refused) {
            (Ok(Ok(())), false) => in_memory_topic.add_accepted_op(hash, op),
            (Ok(Ok(())), true) => {
                in_memory_topic.record_refused_op(hash);
                problems.push(Problem::new(
                    SCENARIOS_PATH,
                    ProblemKind::ScenarioAccepted(format!(
                        "{at} should be refused, but the rules accept it"
                    )),
                ));
            }
            (Ok(Err(refusal)), refused) => {
                in_memory_topic.record_refused_op(hash);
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
            (Err(_), true) => in_memory_topic.record_refused_op(hash),
        }
    }
    (in_memory_topic, problems)
}

struct UnknownStep(String);

/// The payload as the rules get it: each `{ "$step": name }` replaced by the
/// hash of the earlier step with that name, as it would be written in the
/// app. Any other text stays as it is, whatever it says.
fn replace_step_names_with_hashes(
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
                .map(|(field, value)| {
                    Ok((
                        field.clone(),
                        replace_step_names_with_hashes(value, hash_by_name)?,
                    ))
                })
                .collect::<Result<Map<String, Value>, _>>()?
                .into(),
        },
        Value::Array(items) => items
            .iter()
            .map(|item| replace_step_names_with_hashes(item, hash_by_name))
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

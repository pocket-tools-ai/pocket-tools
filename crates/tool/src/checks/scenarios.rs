use std::collections::{BTreeMap, HashMap};

use crate::{
    Author, InMemoryTopic, OpHash, OpTypeLookup, Problem, ProblemKind, RulesVerdict, Tool,
    WrittenOp, bundle::layout::SCENARIOS_PATH,
};
use serde::Deserialize;
use serde_json::{Map, Value};

// Each step runs validate.js: more would keep a server or phone busy for long.
const MAX_STEPS: usize = 500;

/// Later payloads refer to `name` as `{ "$step": name }`. `author` is a plain
/// word, not a key.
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
    pub fn check_scenarios(&self) -> Vec<Problem> {
        let scenarios = match self.scenarios() {
            Ok(scenarios) => scenarios,
            Err(problem) => return vec![problem],
        };
        let play =
            |(topic_type, steps): (&String, &Vec<Step>)| play_topic(self, topic_type, steps).1;
        scenarios.iter().flat_map(play).collect()
    }

    pub fn scenario_operations(&self) -> BTreeMap<String, Vec<(OpHash, WrittenOp)>> {
        let scenarios = self.scenarios().unwrap_or_default();
        let operations = scenarios.into_iter().map(|(topic_type, steps)| {
            let (topic, _) = play_topic(self, &topic_type, &steps);
            let accepted = topic.ops().to_vec();
            (topic_type, accepted)
        });
        operations.collect()
    }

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
        // Only now: no operation refers to itself.
        if let Some(name) = &step.name {
            hash_by_name.insert(name.clone(), hash);
        }
        match (in_memory_topic.validate(&op), step.refused) {
            (RulesVerdict::Accepted, false) => in_memory_topic.add_accepted_op(hash, op),
            (RulesVerdict::Accepted, true) => {
                in_memory_topic.record_refused_op(hash);
                problems.push(Problem::new(
                    SCENARIOS_PATH,
                    ProblemKind::ScenarioAccepted(format!(
                        "{at} should be refused, but the rules accept it"
                    )),
                ));
            }
            (RulesVerdict::Refused(refusal), refused) => {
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
            (RulesVerdict::NamesMissingOp(missing), false) => problems.push(Problem::new(
                SCENARIOS_PATH,
                ProblemKind::ScenarioRefused(format!(
                    "{at} should be accepted, but {missing}: no earlier step wrote it"
                )),
            )),
            // On a device it would wait forever, so what names it is never
            // accepted either.
            (RulesVerdict::NamesMissingOp(_), true) => in_memory_topic.record_refused_op(hash),
        }
    }
    (in_memory_topic, problems)
}

struct UnknownStep(String);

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

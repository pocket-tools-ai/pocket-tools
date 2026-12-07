use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use tool::{Op, OpRules, OpType, OpTypeLookup, Tool};

use crate::{
    accepted::Accepted,
    checks::{CHECKS_FILE, Finding, FindingKind},
};

// Each step runs validate.js once; past this, checks.json would keep a server
// or phone checking for long.
const MAX_STEPS: usize = 500;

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
pub fn problems(tool: &Tool) -> Vec<Finding> {
    let checks: Map<String, Value> = match serde_json::from_slice(&tool.files()[CHECKS_FILE]) {
        Ok(checks) => checks,
        Err(error) => {
            return vec![Finding::new(
                FindingKind::ChecksFileInvalid,
                CHECKS_FILE,
                format!(
                    "{CHECKS_FILE} must be an object with a list of steps for each topic type: {error}"
                ),
            )];
        }
    };
    let steps: usize = checks
        .values()
        .filter_map(Value::as_array)
        .map(Vec::len)
        .sum();
    if steps > MAX_STEPS {
        return vec![Finding::new(
            FindingKind::ChecksFileInvalid,
            CHECKS_FILE,
            format!("{CHECKS_FILE} has {steps} steps; up to {MAX_STEPS} are played"),
        )];
    }
    let mut problems = Vec::new();
    for (topic_type, steps) in &checks {
        match serde_json::from_value::<Vec<Step>>(steps.clone()) {
            Ok(steps) => problems.extend(play_topic(tool, topic_type, &steps)),
            Err(error) => problems.push(Finding::new(
                FindingKind::ChecksFileInvalid,
                CHECKS_FILE,
                format!("{CHECKS_FILE}: {topic_type}: {error}"),
            )),
        }
    }
    problems
}

fn play_topic(tool: &Tool, topic_type: &str, steps: &[Step]) -> Vec<Finding> {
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
        if !has_own_rules(tool, topic_type, &step.op_type) {
            problems.push(Finding::new(
                FindingKind::StepUnknownOpType,
                CHECKS_FILE,
                format!(
                    "{at}: topic type {topic_type} has no operation type {} with rules of its own",
                    step.op_type
                ),
            ));
            continue;
        }
        if let Some(name) = &step.name
            && !names.insert(name.clone())
        {
            problems.push(Finding::new(
                FindingKind::StepNameTaken,
                CHECKS_FILE,
                format!("{at}: another step is already called {name}"),
            ));
            continue;
        }
        let hash = step
            .name
            .clone()
            // Shaped like a real hash, so no step name can be the same.
            .unwrap_or_else(|| format!("{:064x}", index + 1));
        let op = Op {
            hash,
            author: author.to_string(),
            timestamp: (index as u64 + 1) * 1000,
            op_type: step.op_type.clone(),
            payload: step.payload.clone(),
            deps: Vec::new(),
        };
        let outcome = tool.validate(topic_type, &op, &accepted);
        match (outcome, step.refused) {
            (Ok(()), false) => accepted.push(json!(op)),
            (Ok(()), true) => problems.push(Finding::new(
                FindingKind::StepAccepted,
                CHECKS_FILE,
                format!("{at} should be refused, but the rules accept it"),
            )),
            (Err(refusal), false) => problems.push(Finding::new(
                FindingKind::StepRefused,
                CHECKS_FILE,
                format!("{at} should be accepted, but {refusal}"),
            )),
            (Err(_), true) => {}
        }
    }
    problems
}

fn has_own_rules(tool: &Tool, topic_type: &str, op_type: &str) -> bool {
    matches!(
        tool.op_type(topic_type, op_type),
        Ok(OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { .. },
            ..
        }))
    )
}

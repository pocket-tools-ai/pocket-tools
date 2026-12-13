use std::collections::HashSet;

use crate::{Op, OpRules, OpType, OpTypeLookup, Playground, Problem, ProblemKind, Tool};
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

/// One operation of `scenarios.json`: written after every step accepted before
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
    let mut names = HashSet::new();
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
            && !names.insert(name.clone())
        {
            problems.push(problem(
                ProblemKind::ScenarioNameTaken,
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
            blobs: Vec::new(),
            rules: tool.rules_hash().to_string(),
        };
        let outcome = playground.validate(&op);
        match (outcome, step.refused) {
            (Ok(()), false) => playground.keep(op),
            (Ok(()), true) => problems.push(problem(
                ProblemKind::ScenarioAccepted,
                format!("{at} should be refused, but the rules accept it"),
            )),
            (Err(refusal), false) => problems.push(problem(
                ProblemKind::ScenarioRefused,
                format!("{at} should be accepted, but {refusal}"),
            )),
            (Err(_), true) => {}
        }
    }
    problems
}

fn has_own_rules(tool: &Tool, topic_type: &str, op_type: &str) -> bool {
    matches!(
        tool.op_type(&tool.rules_hash().to_string(), topic_type, op_type),
        Ok(OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { .. },
            ..
        }))
    )
}

use sandbox::Sandbox;
use schema::{SchemaError, SchemaValidator};
use serde::Serialize;
use serde_json::Value;
use tool::{OpRules, Tool, ToolBundle};

use crate::{fuzz, play, refs};

/// What a node can say about a `.tool` file before keeping or installing it.
/// `problems` stop it; `notes` are worth fixing but stop nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub valid: bool,
    pub problems: Vec<String>,
    pub notes: Vec<String>,
}

pub const CHECKS_FILE: &str = "checks.json";
pub const README_FILE: &str = "README.md";

/// Every check, from whether the files make a tool at all to what its rules
/// do with made-up operations.
pub fn check(
    bundle: &ToolBundle,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    seed: u32,
) -> Report {
    let mut report = Report::default();
    match bundle.tool() {
        Ok(tool) => check_tool(&tool, validator, sandbox, seed, &mut report),
        Err(error) => report.problems.push(error.to_string()),
    }
    report.valid = report.problems.is_empty();
    report
}

fn check_tool(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    seed: u32,
    report: &mut Report,
) {
    report.problems.extend(tool.problems(validator, sandbox));
    if !tool.files().contains_key(README_FILE) {
        report.notes.push(format!(
            "{README_FILE} is missing: it tells whoever gets the tool later that it is an eina de butxaca and where to read how to change it"
        ));
    }
    if !report.problems.is_empty() {
        return;
    }
    report.problems.extend(example_problems(tool, validator));
    let broken_refs = refs::problems(tool);
    let fuzzable = broken_refs.is_empty();
    report.problems.extend(broken_refs);
    if tool.files().contains_key(CHECKS_FILE) {
        report
            .problems
            .extend(play::problems(tool, validator, sandbox));
    }
    if fuzzable {
        let findings = fuzz::run(tool, validator, sandbox, seed);
        report.problems.extend(findings.problems);
        report.notes.extend(findings.notes);
    }
}

/// A schema's `examples` show what its payloads look like, so each must fit.
fn example_problems(tool: &Tool, validator: &dyn SchemaValidator) -> Vec<String> {
    let mut problems = Vec::new();
    for (topic_type, op_type, schema, _) in defined_op_types(tool) {
        let Some(Value::Array(examples)) = schema.get("examples") else {
            continue;
        };
        for (index, example) in examples.iter().enumerate() {
            if let Err(SchemaError::Mismatch(reason)) = validator.check(schema, example) {
                problems.push(format!(
                    "topics/{topic_type}/ops/{op_type}/schema.json's example {} does not match the schema: {reason}",
                    index + 1
                ));
            }
        }
    }
    problems
}

/// Each operation type whose schema and validate the tool wrote itself, as
/// (topic type, operation type, schema, validate source).
pub(crate) fn defined_op_types(tool: &Tool) -> Vec<(&str, &str, &Value, &str)> {
    let mut found = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
        for (op_type, declared) in &topic.op_types {
            if let OpRules::DefinedByTool {
                schema,
                validate_source,
            } = &declared.rules
            {
                found.push((
                    topic_type.as_str(),
                    op_type.as_str(),
                    schema,
                    validate_source.as_str(),
                ));
            }
        }
    }
    found
}

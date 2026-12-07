use sandbox::Sandbox;
use schema::{SchemaError, SchemaValidator};
use serde::Serialize;
use serde_json::{Value, json};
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

/// Every check, from whether the zip opens to what the rules do with
/// made-up operations. Returns the tool when it could be read at all.
pub fn check_zip(
    zip: &[u8],
    max_unpacked_bytes: u64,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    seed: u32,
) -> (Option<Tool>, Report) {
    let mut report = Report::default();
    let tool = match ToolBundle::from_zip(zip, max_unpacked_bytes) {
        Ok(bundle) => match bundle.tool() {
            Ok(tool) => Some(tool),
            Err(error) => {
                report.problems.push(error.to_string());
                None
            }
        },
        Err(error) => {
            report
                .problems
                .push(format!("this is not a .tool file: {error}"));
            None
        }
    };
    if let Some(tool) = &tool {
        check_tool(tool, validator, sandbox, seed, &mut report);
    }
    report.valid = report.problems.is_empty();
    (tool, report)
}

fn check_tool(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    seed: u32,
    report: &mut Report,
) {
    report
        .problems
        .extend(install_problems(tool, validator, sandbox));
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

/// Everything that would stop the tool from judging its operations: schemas
/// that don't compile, scripts that don't load or don't export their
/// function. Empty when the tool is sound.
pub fn install_problems(
    tool: &Tool,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
        for (message_type, schema) in &topic.ephemeral_schemas {
            if let Err(SchemaError::InvalidSchema(reason)) = validator.check(schema, &json!({})) {
                problems.push(format!(
                    "topics/{topic_type}/ephemeral/{message_type}/schema.json: {reason}"
                ));
            }
        }
        for (op_type, declared) in &topic.op_types {
            let folder = format!("topics/{topic_type}/ops/{op_type}");
            if let OpRules::DefinedByTool {
                schema,
                validate_source,
            } = &declared.rules
            {
                if let Err(SchemaError::InvalidSchema(reason)) = validator.check(schema, &json!({}))
                {
                    problems.push(format!("{folder}/schema.json: {reason}"));
                }
                problems.extend(syntax_problem(
                    sandbox,
                    &folder,
                    "validate",
                    validate_source,
                ));
            }
            if let Some(notify_source) = &declared.notify_source {
                problems.extend(syntax_problem(sandbox, &folder, "notify", notify_source));
            }
        }
    }
    problems
}

/// Whether the file is JavaScript that exports the function, which is all
/// the app can know of a rule before it judges real operations.
fn syntax_problem(
    sandbox: &dyn Sandbox,
    folder: &str,
    function: &str,
    source: &str,
) -> Option<String> {
    let limits = sandbox::Limits {
        steps: 100,
        memory_bytes: 16 * 1024 * 1024,
    };
    let problem = sandbox.exports(source, function, limits).err()?;
    Some(format!("{folder}/{function}.js {problem}"))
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

use sandbox::Sandbox;
use schema::{SchemaError, SchemaValidator};
use serde_json::json;

use crate::{OpRules, Tool};

// Only whether the file loads and exports the function: what it does with
// real operations can't be known before it judges them.
const EXPORT_CHECK_LIMITS: sandbox::Limits = sandbox::Limits {
    steps: 100,
    memory_bytes: 16 * 1024 * 1024,
};

impl Tool {
    /// What would stop every node from using this tool's rules: schemas that
    /// don't compile, scripts that don't load or don't export their function.
    /// Empty when it is sound.
    pub fn problems(&self, validator: &dyn SchemaValidator, sandbox: &dyn Sandbox) -> Vec<String> {
        let mut problems = Vec::new();
        for (topic_type, topic) in &self.topic_types {
            for (message_type, schema) in &topic.ephemeral_schemas {
                if let Err(SchemaError::InvalidSchema(reason)) = validator.check(schema, &json!({}))
                {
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
                    if let Err(SchemaError::InvalidSchema(reason)) =
                        validator.check(schema, &json!({}))
                    {
                        problems.push(format!("{folder}/schema.json: {reason}"));
                    }
                    problems.extend(export_problem(
                        sandbox,
                        &folder,
                        "validate",
                        validate_source,
                    ));
                }
                if let Some(notify_source) = &declared.notify_source {
                    problems.extend(export_problem(sandbox, &folder, "notify", notify_source));
                }
            }
        }
        problems
    }
}

fn export_problem(
    sandbox: &dyn Sandbox,
    folder: &str,
    function: &str,
    source: &str,
) -> Option<String> {
    let problem = sandbox
        .exports(source, function, EXPORT_CHECK_LIMITS)
        .err()?;
    Some(format!("{folder}/{function}.js {problem}"))
}

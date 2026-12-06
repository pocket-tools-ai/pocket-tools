use sandbox::{NoLookups, Sandbox, SandboxError};
use schema::{SchemaError, SchemaValidator};
use serde_json::{Map, json};
use tool::{OpRules, ToolBundle};

/// Everything that would stop the tool from loading or from judging its
/// operations. Empty when the tool is sound.
pub fn check(
    bundle: &ToolBundle,
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
) -> Vec<String> {
    let tool = match bundle.tool() {
        Ok(tool) => tool,
        Err(error) => return vec![error.to_string()],
    };
    let mut problems = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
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

/// Calls the function with an empty operation: what it returns or throws
/// does not matter here, only whether the file is JavaScript that exports it.
fn syntax_problem(
    sandbox: &dyn Sandbox,
    folder: &str,
    function: &str,
    source: &str,
) -> Option<String> {
    let called = sandbox.call(
        source,
        function,
        &json!({ "payload": {}, "deps": [] }),
        &Map::new(),
        &NoLookups,
        sandbox::Limits {
            steps: 100,
            memory_bytes: 16 * 1024 * 1024,
        },
    );
    match called {
        Err(SandboxError::InvalidSource(reason)) => {
            Some(format!("{folder}/{function}.js: {reason}"))
        }
        Err(SandboxError::Threw(reason)) if reason.contains("into") => Some(format!(
            "{folder}/{function}.js does not export a function called {function}"
        )),
        _ => None,
    }
}

use std::sync::{Arc, Mutex};

use jsonschema::{Keyword, ValidationError, paths::Location};
use serde_json::{Map, Value};
use tool::Tool;

use crate::checks::defined_op_types;

/// A schema marks a string holding another operation's hash with
/// `"refersTo"`: the operation type it refers to, or a list of them. The app
/// ignores it; the checks use it to try rules with references that point at
/// the right type, the wrong type and nothing.
pub const KEYWORD: &str = "refersTo";

/// The operation types a `refersTo` value names, if it is well formed.
pub fn targets(value: &Value) -> Option<Vec<String>> {
    match value {
        Value::String(target) => Some(vec![target.clone()]),
        Value::Array(list) => list
            .iter()
            .map(|target| target.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .filter(|targets| !targets.is_empty()),
        _ => None,
    }
}

struct Annotation;

impl<'i> Keyword<'i> for Annotation {
    fn validate(&self, _: &'i Value) -> Result<(), ValidationError<'i>> {
        Ok(())
    }

    fn is_valid(&self, _: &'i Value) -> bool {
        true
    }
}

/// Every `refersTo` in a schema, as (JSON pointer of the schema that has it,
/// its targets if well formed), found by jsonschema as it compiles the schema,
/// so only where JSON Schema holds schemas. A definition no `$ref` uses is
/// left out: it constrains nothing.
pub fn find(schema: &Value) -> Vec<(String, Option<Vec<String>>)> {
    let found: Arc<Mutex<Vec<(String, Option<Vec<String>>)>>> = Arc::default();
    let sink = found.clone();
    let suffix = format!("/{KEYWORD}");
    let compiled = jsonschema::options()
        .with_keyword(
            KEYWORD,
            move |_: &Map<String, Value>, value: &Value, location: Location| {
                let holder = location
                    .as_str()
                    .strip_suffix(suffix.as_str())
                    .unwrap_or("");
                let holder = if holder.is_empty() { "/" } else { holder };
                sink.lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push((holder.to_string(), targets(value)));
                Ok(Box::new(Annotation) as Box<dyn for<'i> Keyword<'i>>)
            },
        )
        .build(schema);
    // A schema that doesn't compile is reported by the install checks.
    if compiled.is_err() {
        return Vec::new();
    }
    let mut found = std::mem::take(
        &mut *found
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    found.sort();
    found.dedup();
    found
}

/// `refersTo` must name operation types of the same topic type, the only
/// ones `ctx.get` can return.
pub fn problems(tool: &Tool) -> Vec<String> {
    let mut problems = Vec::new();
    for (topic_type, op_type, schema, _) in defined_op_types(tool) {
        let declared = &tool.topic_types[topic_type].op_types;
        for (path, targets) in find(schema) {
            let at = format!("topics/{topic_type}/ops/{op_type}/schema.json at {path}");
            let Some(targets) = targets else {
                problems.push(format!(
                    "{at}: \"{KEYWORD}\" must be the name of an operation type, or a list of them"
                ));
                continue;
            };
            for target in targets {
                if !declared.contains_key(&target) {
                    problems.push(format!(
                        "{at} refers to {target}, but topic type {topic_type} has no operation type called that"
                    ));
                }
            }
        }
    }
    problems
}
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_the_keyword_counts_not_a_property_with_its_name() {
        let schema = json!({
            "type": "object",
            "properties": {
                "refersTo": { "type": "string" },
                "examples": { "type": "string", "refersTo": "create-poll" },
                "options": { "type": "array", "items": { "refersTo": ["a", "b"] } }
            },
            "examples": [{ "refersTo": "nothing" }]
        });
        assert_eq!(
            find(&schema),
            vec![
                (
                    "/properties/examples".to_string(),
                    Some(vec!["create-poll".to_string()])
                ),
                (
                    "/properties/options/items".to_string(),
                    Some(vec!["a".to_string(), "b".to_string()])
                ),
            ]
        );
    }
}

use serde_json::Value;
use tool::Tool;

use crate::checks::defined_op_types;

/// A schema marks a string holding another operation's hash with
/// `"refersTo"`: the operation type it refers to, or a list of them. The app
/// ignores it; the checks use it to try rules with references that point at
/// the right type, the wrong type and nothing.
pub const KEYWORD: &str = "refersTo";

/// The operation types a schema node's `refersTo` names, if it has one that
/// is well formed.
pub fn targets(node: &Value) -> Option<Vec<String>> {
    match node.get(KEYWORD)? {
        Value::String(target) => Some(vec![target.clone()]),
        Value::Array(list) => list
            .iter()
            .map(|target| target.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .filter(|targets| !targets.is_empty()),
        _ => None,
    }
}

/// Every `refersTo` in a schema, as (JSON pointer, its targets if well formed).
pub fn find(schema: &Value) -> Vec<(String, Option<Vec<String>>)> {
    let mut found = Vec::new();
    walk(schema, "", &mut found);
    found
}

fn walk(node: &Value, at: &str, found: &mut Vec<(String, Option<Vec<String>>)>) {
    let Value::Object(map) = node else {
        return;
    };
    if map.contains_key(KEYWORD) {
        let path = if at.is_empty() { "/" } else { at };
        found.push((path.to_string(), targets(node)));
    }
    // Only the keywords that hold schemas: anywhere else a "refersTo" is a
    // property name or part of an example, not this keyword.
    for (key, child) in map {
        let here = format!("{at}/{key}");
        match (key.as_str(), child) {
            (
                "properties" | "patternProperties" | "$defs" | "definitions" | "dependentSchemas",
                Value::Object(named),
            ) => {
                for (name, schema) in named {
                    walk(schema, &format!("{here}/{name}"), found);
                }
            }
            ("allOf" | "anyOf" | "oneOf" | "prefixItems" | "items", Value::Array(schemas)) => {
                for (index, schema) in schemas.iter().enumerate() {
                    walk(schema, &format!("{here}/{index}"), found);
                }
            }
            (
                "items"
                | "additionalItems"
                | "additionalProperties"
                | "unevaluatedItems"
                | "unevaluatedProperties"
                | "contains"
                | "propertyNames"
                | "not"
                | "if"
                | "then"
                | "else",
                schema,
            ) => walk(schema, &here, found),
            _ => {}
        }
    }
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

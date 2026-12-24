use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{DefinitionHash, ProblemKind, Schema};

/// What can be asked of a tool. Two tools connect when both have the same
/// one, by its hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub hash: DefinitionHash,
    /// What it is called for the person, who never sees the rest.
    pub title: String,
    /// What it does, for whoever writes a tool that asks or answers it.
    pub description: String,
    pub input: Schema,
    pub output: Schema,
    pub effect: Effect,
    json: Value,
}

/// What answering does to the tool that answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    Reads,
    Adds,
    /// It may also change or delete what is there.
    Changes,
}

/// An MCP tool, as its `tools/list` describes one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpTool {
    // Part of the definition, as all of its JSON: here only required.
    #[serde(rename = "name")]
    _name: String,
    title: String,
    description: String,
    input_schema: Value,
    output_schema: Value,
    #[serde(default)]
    annotations: McpAnnotations,
}

/// The defaults are MCP's: what says nothing may do anything.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
struct McpAnnotations {
    read_only_hint: bool,
    destructive_hint: bool,
}

impl Default for McpAnnotations {
    fn default() -> Self {
        McpAnnotations {
            read_only_hint: false,
            destructive_hint: true,
        }
    }
}

impl McpAnnotations {
    fn effect(&self) -> Effect {
        match (self.read_only_hint, self.destructive_hint) {
            (true, _) => Effect::Reads,
            (false, false) => Effect::Adds,
            (false, true) => Effect::Changes,
        }
    }
}

impl Definition {
    pub(crate) fn read(json: Value) -> Result<Self, ProblemKind> {
        let mcp_tool = McpTool::deserialize(&json)
            .map_err(|error| ProblemKind::InvalidJson(error.to_string()))?;
        Ok(Definition {
            hash: DefinitionHash::of(canonical(&json).as_bytes()),
            title: one_line(&mcp_tool.title)?,
            description: mcp_tool.description,
            input: object_schema(mcp_tool.input_schema, "inputSchema")?,
            output: object_schema(mcp_tool.output_schema, "outputSchema")?,
            effect: mcp_tool.annotations.effect(),
            json,
        })
    }

    pub fn json(&self) -> &Value {
        &self.json
    }
}

fn one_line(title: &str) -> Result<String, ProblemKind> {
    crate::tool_name(title)
        .filter(|kept| kept == title)
        .ok_or(ProblemKind::NotATitle)
}

fn object_schema(schema: Value, field: &str) -> Result<Schema, ProblemKind> {
    if schema["type"] != "object" {
        return Err(ProblemKind::NotAnObjectSchema(field.to_string()));
    }
    Schema::compile(schema)
        .map_err(|reason| ProblemKind::InvalidSchema(format!("{field}: {reason}")))
}

/// The same text for the same JSON, whatever its spacing and the order of
/// its keys.
fn canonical(json: &Value) -> String {
    match json {
        Value::Object(fields) => {
            let mut fields: Vec<_> = fields.iter().collect();
            fields.sort_by_key(|(key, _)| *key);
            let fields: Vec<String> = fields
                .into_iter()
                .map(|(key, value)| format!("{}:{}", Value::from(key.as_str()), canonical(value)))
                .collect();
            format!("{{{}}}", fields.join(","))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", items.join(","))
        }
        scalar => scalar.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn planned_meals() -> Value {
        json!({
            "name": "planned-meals",
            "title": "Àpats planificats",
            "description": "The meals planned between two days",
            "inputSchema": { "type": "object" },
            "outputSchema": { "type": "object" },
            "annotations": { "readOnlyHint": true }
        })
    }

    fn with(field: &str, value: Value) -> Value {
        let mut json = planned_meals();
        json[field] = value;
        json
    }

    #[test]
    fn the_hash_does_not_depend_on_how_the_json_is_laid_out() {
        let one: Value =
            serde_json::from_str(r#"{ "b": [1, {"d": 1, "c": 2}], "a": "x" }"#).unwrap();
        let other: Value = serde_json::from_str(r#"{"a":"x","b":[1,{"c":2,"d":1}]}"#).unwrap();
        assert_eq!(canonical(&one), r#"{"a":"x","b":[1,{"c":2,"d":1}]}"#);
        assert_eq!(canonical(&one), canonical(&other));
    }

    #[test]
    fn another_word_makes_another_definition() {
        let one = Definition::read(planned_meals()).unwrap();
        let other = Definition::read(with("description", json!("Meals between two days"))).unwrap();
        assert_ne!(one.hash, other.hash);
    }

    #[test]
    fn what_says_nothing_of_what_it_does_may_change_anything() {
        let effect_of = |annotations| {
            Definition::read(with("annotations", annotations))
                .unwrap()
                .effect
        };
        assert_eq!(effect_of(json!({})), Effect::Changes);
        assert_eq!(effect_of(json!({ "destructiveHint": false })), Effect::Adds);
        assert_eq!(effect_of(json!({ "readOnlyHint": true })), Effect::Reads);
    }

    #[test]
    fn what_is_not_a_definition_says_why() {
        let refused = |json| Definition::read(json).unwrap_err();
        assert!(matches!(
            refused(with("annotations", json!({ "readonlyHint": true }))),
            ProblemKind::InvalidJson(_)
        ));
        assert_eq!(
            refused(with("title", json!("two\nlines"))),
            ProblemKind::NotATitle
        );
        assert_eq!(
            refused(with("outputSchema", json!({ "type": "array" }))),
            ProblemKind::NotAnObjectSchema("outputSchema".to_string())
        );
        let mut without_output = planned_meals();
        without_output
            .as_object_mut()
            .unwrap()
            .remove("outputSchema");
        assert!(matches!(
            refused(without_output),
            ProblemKind::InvalidJson(_)
        ));
    }
}

use rmcp::model::{JsonObject, ToolAnnotations};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{DefinitionHash, ProblemKind, Schema};

/// What can be called of a tool, written as an MCP tool. One tool can call
/// another when both have the same one, by its hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub hash: DefinitionHash,
    /// What it is called for the person, who never sees the rest.
    pub title: String,
    /// What it does, for whoever writes a tool that calls or answers it.
    pub description: String,
    pub input: Schema,
    pub output: Schema,
    annotations: ToolAnnotations,
    json: Value,
}

impl Definition {
    pub(crate) fn read(json: Value) -> Result<Self, ProblemKind> {
        let invalid = |error: serde_json::Error| ProblemKind::InvalidJson(error.to_string());
        let mcp_tool = rmcp::model::Tool::deserialize(&json).map_err(invalid)?;
        let missing = |field: &str| ProblemKind::InvalidJson(format!("missing field `{field}`"));
        let title = mcp_tool.title.ok_or_else(|| missing("title"))?;
        let description = mcp_tool.description.ok_or_else(|| missing("description"))?;
        let output = mcp_tool
            .output_schema
            .ok_or_else(|| missing("outputSchema"))?;
        Ok(Definition {
            hash: DefinitionHash::of(&serde_jcs::to_vec(&json).map_err(invalid)?),
            title: one_line(&title)?,
            description: description.into_owned(),
            input: object_schema(&mcp_tool.input_schema, "inputSchema")?,
            output: object_schema(&output, "outputSchema")?,
            annotations: mcp_tool.annotations.unwrap_or_default(),
            json,
        })
    }

    pub fn is_read_only(&self) -> bool {
        self.annotations.read_only_hint == Some(true)
    }

    /// Whether it may change or delete what is there, not only add to it. As
    /// in MCP, one that doesn't say may.
    pub fn is_destructive(&self) -> bool {
        !self.is_read_only() && self.annotations.is_destructive()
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

fn object_schema(schema: &JsonObject, field: &str) -> Result<Schema, ProblemKind> {
    if schema.get("type") != Some(&json!("object")) {
        return Err(ProblemKind::NotAnObjectSchema(field.to_string()));
    }
    Schema::compile(Value::Object(schema.clone()))
        .map_err(|reason| ProblemKind::InvalidSchema(format!("{field}: {reason}")))
}

#[cfg(test)]
mod tests {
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
        let one: Value = serde_json::from_str(
            r#"{ "name": "a", "title": "A", "description": "",
                "inputSchema": { "type": "object" }, "outputSchema": { "type": "object" } }"#,
        )
        .unwrap();
        let other: Value = serde_json::from_str(
            r#"{"outputSchema":{"type":"object"},"inputSchema":{"type":"object"},"description":"","title":"A","name":"a"}"#,
        )
        .unwrap();
        let hash_of = |json| Definition::read(json).unwrap().hash;
        assert_eq!(hash_of(one), hash_of(other));
    }

    #[test]
    fn another_word_makes_another_definition() {
        let one = Definition::read(planned_meals()).unwrap();
        let other = Definition::read(with("description", json!("Meals between two days"))).unwrap();
        assert_ne!(one.hash, other.hash);
    }

    #[test]
    fn what_says_nothing_of_what_it_does_may_change_anything() {
        let does = |annotations| {
            let definition = Definition::read(with("annotations", annotations)).unwrap();
            (definition.is_read_only(), definition.is_destructive())
        };
        assert_eq!(does(json!({})), (false, true));
        assert_eq!(does(json!({ "destructiveHint": false })), (false, false));
        assert_eq!(does(json!({ "readOnlyHint": true })), (true, false));
    }

    #[test]
    fn what_is_not_a_definition_says_why() {
        let refused = |json| Definition::read(json).unwrap_err();
        assert!(matches!(
            refused(with("annotations", json!({ "readOnlyHint": "yes" }))),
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

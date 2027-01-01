use rmcp::model::{JsonObject, ToolAnnotations};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{DefinitionHash, ProblemKind, Schema};

/// What a query or a mutation takes and gives, written as an MCP tool. Other
/// tools know it by this, if it is exported.
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub hash: DefinitionHash,
    pub title: String,
    pub description: String,
    pub input: Schema,
    pub output: Schema,
    annotations: ToolAnnotations,
}

/// Who it says something to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefinitionOf {
    /// Other tools too, and the person, who is asked about it.
    Exported,
    /// Only the tool's own code, which needs to be told less.
    Internal,
}

impl Definition {
    pub(crate) fn read(json: Value, of: DefinitionOf) -> Result<Self, ProblemKind> {
        let invalid = |error: serde_json::Error| ProblemKind::InvalidJson(error.to_string());
        let mcp_tool = rmcp::model::Tool::deserialize(&json).map_err(invalid)?;
        let missing = |field: &str| ProblemKind::InvalidJson(format!("missing field `{field}`"));
        let input = object_schema(&mcp_tool.input_schema, "inputSchema")?;
        let (title, description, output) = match of {
            DefinitionOf::Exported => {
                let title = mcp_tool.title.ok_or_else(|| missing("title"))?;
                let output = mcp_tool.output_schema;
                let output = output.ok_or_else(|| missing("outputSchema"))?;
                (
                    one_line(&title)?,
                    mcp_tool.description.ok_or_else(|| missing("description"))?,
                    object_schema(&output, "outputSchema")?,
                )
            }
            DefinitionOf::Internal => (
                mcp_tool.title.unwrap_or_else(|| mcp_tool.name.to_string()),
                mcp_tool.description.unwrap_or_default(),
                match mcp_tool.output_schema {
                    Some(output) => schema(&output, "outputSchema")?,
                    None => schema(&gives_nothing(), "outputSchema")?,
                },
            ),
        };
        Ok(Definition {
            hash: DefinitionHash::of(&serde_jcs::to_vec(&json).map_err(invalid)?),
            title,
            description: description.into_owned(),
            input,
            output,
            annotations: mcp_tool.annotations.unwrap_or_default(),
        })
    }

    pub fn is_read_only(&self) -> bool {
        self.annotations.read_only_hint == Some(true)
    }

    /// As in MCP, one that doesn't say is.
    pub fn is_destructive(&self) -> bool {
        !self.is_read_only() && self.annotations.is_destructive()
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
    self::schema(schema, field)
}

fn gives_nothing() -> JsonObject {
    JsonObject::from_iter([("type".to_string(), json!("null"))])
}

fn schema(schema: &JsonObject, field: &str) -> Result<Schema, ProblemKind> {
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
        let hash_of = |json| Definition::read(json, DefinitionOf::Exported).unwrap().hash;
        assert_eq!(hash_of(one), hash_of(other));
    }

    #[test]
    fn another_word_makes_another_definition() {
        let one = Definition::read(planned_meals(), DefinitionOf::Exported).unwrap();
        let other = Definition::read(
            with("description", json!("Meals between two days")),
            DefinitionOf::Exported,
        )
        .unwrap();
        assert_ne!(one.hash, other.hash);
    }

    #[test]
    fn what_says_nothing_of_what_it_does_may_change_anything() {
        let does = |annotations| {
            let definition =
                Definition::read(with("annotations", annotations), DefinitionOf::Exported).unwrap();
            (definition.is_read_only(), definition.is_destructive())
        };
        assert_eq!(does(json!({})), (false, true));
        assert_eq!(does(json!({ "destructiveHint": false })), (false, false));
        assert_eq!(does(json!({ "readOnlyHint": true })), (true, false));
    }

    #[test]
    fn what_is_not_a_definition_says_why() {
        let refused = |json| Definition::read(json, DefinitionOf::Exported).unwrap_err();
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

    #[test]
    fn an_internal_one_says_only_what_goes_in_and_out() {
        let internal = |json| Definition::read(json, DefinitionOf::Internal);
        let one = json!({ "name": "ask", "inputSchema": { "type": "object" } });
        let gives_nothing = internal(one.clone()).unwrap();
        assert!(gives_nothing.output.check(&Value::Null).is_ok());
        assert!(gives_nothing.output.check(&json!(1)).is_err());
        let mut gives_a_list = one;
        gives_a_list["outputSchema"] = json!({ "type": "array" });
        let gives_a_list = internal(gives_a_list).unwrap();
        assert!(gives_a_list.output.check(&json!([1])).is_ok());
    }
}

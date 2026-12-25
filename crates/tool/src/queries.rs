//! A tool's queries: what other tools may ask of its data, through the AI
//! engine and with the person's leave. Each is a file `queries/<file>.js`
//! that exports `name`, `description` (what the model reads to choose it,
//! and the person to allow it) and `run(topics)`, given every operation of
//! the tool's topics without a key, by type, in the order the tool's own
//! screens get them.

use serde_json::{Map, Value};

use crate::{
    Tool,
    rules::sandbox::{Limits, NoContext, SandboxError, Script},
};

// Only on this device and only when asked, so unlike a rule's limits these
// are not part of the protocol: a query reads a whole topic.
const QUERY_LIMITS: Limits = Limits {
    steps: 20_000,
    memory_bytes: 64 * 1024 * 1024,
};

#[derive(Clone, Debug)]
pub struct Query {
    pub file: String,
    pub name: String,
    pub description: String,
    script: Script,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    #[error("{0} {1}")]
    Script(String, SandboxError),
    #[error("{0} does not export {1} as a text")]
    Missing(String, &'static str),
    #[error("{0} is not UTF-8")]
    NotText(String),
}

impl Query {
    pub fn compile(file: &str, source: &[u8]) -> Result<Query, QueryError> {
        let source = String::from_utf8(source.to_vec())
            .map_err(|_| QueryError::NotText(file.to_string()))?;
        let script =
            Script::compile(source, "run").map_err(|e| QueryError::Script(file.to_string(), e))?;
        let text = |name: &'static str| {
            script
                .exported_text(name)
                .map_err(|e| QueryError::Script(file.to_string(), e))?
                .filter(|text| !text.trim().is_empty())
                .ok_or_else(|| QueryError::Missing(file.to_string(), name))
        };
        Ok(Query {
            file: file.to_string(),
            name: text("name")?,
            description: text("description")?,
            script,
        })
    }

    /// `topics` maps each topic type to its operations, as JSON.
    pub fn run(&self, topics: &Map<String, Value>) -> Result<Value, QueryError> {
        let answered = self.script.call(
            "run",
            &Value::Object(topics.clone()),
            &Map::new(),
            &NoContext,
            QUERY_LIMITS,
        );
        match answered {
            Ok(result) => result.map_err(|e| QueryError::Script(self.file.clone(), e)),
            // `ctx.get` has nothing to answer with here.
            Err(_) => Err(QueryError::Script(
                self.file.clone(),
                SandboxError::Threw("a query is given its operations, it can't look one up".into()),
            )),
        }
    }
}

impl Tool {
    /// The tool's queries, each file compiled; one that doesn't is left out
    /// and said why.
    pub fn queries(&self) -> Vec<Result<Query, QueryError>> {
        self.files()
            .iter()
            .filter(|(path, _)| path.starts_with("queries/") && path.ends_with(".js"))
            .map(|(path, source)| Query::compile(path, source))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_query_says_what_it_is_and_works_out_its_answer_from_the_operations() {
        let source = br#"
            export const name = 'elements_llista';
            export const description = 'Els elements de la llista i si ja estan fets.';
            export function run(topics) {
                return topics.items.filter(op => op.type === 'add-item').map(op => op.payload.text);
            }
        "#;
        let query = Query::compile("queries/list-items.js", source).unwrap();
        assert_eq!(query.name, "elements_llista");
        assert_eq!(
            query.description,
            "Els elements de la llista i si ja estan fets."
        );
        let topics = json!({ "items": [
            { "type": "add-item", "payload": { "text": "pomes" } },
            { "type": "check-item", "payload": { "item": "x", "done": true } },
        ]});
        assert_eq!(query.run(topics.as_object().unwrap()), Ok(json!(["pomes"])));
    }

    #[test]
    fn a_query_without_a_description_is_refused() {
        let source = b"export const name = 'x'; export function run() { return 1; }";
        assert_eq!(
            Query::compile("queries/x.js", source).unwrap_err(),
            QueryError::Missing("queries/x.js".into(), "description")
        );
    }
}

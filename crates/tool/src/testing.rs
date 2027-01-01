use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{Tool, ToolBundle, bundle::layout};

pub fn definition(name: &str, annotations: Value) -> Value {
    json!({
        "name": name,
        "title": name,
        "description": "For a test",
        "inputSchema": { "type": "object" },
        "outputSchema": { "type": "object" },
        "annotations": annotations,
    })
}

#[derive(Clone, Debug)]
pub struct TestTool {
    files: BTreeMap<String, Vec<u8>>,
}

impl Default for TestTool {
    fn default() -> Self {
        Self::new()
    }
}

impl From<&ToolBundle> for TestTool {
    fn from(bundle: &ToolBundle) -> Self {
        TestTool {
            files: bundle.files().clone(),
        }
    }
}

impl From<BTreeMap<String, Vec<u8>>> for TestTool {
    fn from(files: BTreeMap<String, Vec<u8>>) -> Self {
        TestTool { files }
    }
}

impl TestTool {
    pub fn new() -> Self {
        TestTool {
            files: BTreeMap::new(),
        }
        .name("Eina")
        .icon("<svg/>")
    }

    pub fn file(mut self, path: &str, contents: impl AsRef<[u8]>) -> Self {
        self.files
            .insert(path.to_string(), contents.as_ref().to_vec());
        self
    }

    pub fn without(mut self, path: &str) -> Self {
        let removed = self.files.remove(path);
        assert!(removed.is_some(), "there is no {path} to leave out");
        self
    }

    pub fn name(self, name: &str) -> Self {
        let manifest = format!(r#"{{ "name": "{name}", "icon": "icon.svg" }}"#);
        self.file(layout::MANIFEST_PATH, manifest)
    }

    pub fn external_domains(self, domains: &[&str]) -> Self {
        let manifest = self.files[layout::MANIFEST_PATH].clone();
        let mut manifest: Value = serde_json::from_slice(&manifest).expect("a manifest is JSON");
        let with_purposes = domains
            .iter()
            .map(|domain| (domain.to_string(), json!("trobar cançons")));
        manifest["externalDomains"] = Value::Object(with_purposes.collect());
        self.file(layout::MANIFEST_PATH, manifest.to_string())
    }

    pub fn icon(self, svg: impl AsRef<[u8]>) -> Self {
        self.file("icon.svg", svg)
    }

    pub fn ui(self, path: &str, contents: impl AsRef<[u8]>) -> Self {
        self.file(&layout::ui_path(path), contents)
    }

    pub fn public_topic(self, topic_type: &str) -> Self {
        self.topic(topic_type, false)
    }

    pub fn private_topic(self, topic_type: &str) -> Self {
        self.topic(topic_type, true)
    }

    pub fn topic(self, topic_type: &str, private: bool) -> Self {
        let config = format!(r#"{{ "private": {private} }}"#);
        self.file(&format!("rules/topics/{topic_type}/topic.json"), config)
    }

    pub fn op(
        self,
        topic_type: &str,
        op_type: &str,
        schema: impl AsRef<[u8]>,
        validate: impl AsRef<[u8]>,
    ) -> Self {
        self.schema(topic_type, op_type, schema)
            .validate(topic_type, op_type, validate)
    }

    pub fn schema(self, topic_type: &str, op_type: &str, schema: impl AsRef<[u8]>) -> Self {
        let path = format!("rules/topics/{topic_type}/ops/{op_type}/schema.json");
        self.file(&path, schema)
    }

    pub fn validate(self, topic_type: &str, op_type: &str, source: impl AsRef<[u8]>) -> Self {
        let path = format!("rules/topics/{topic_type}/ops/{op_type}/validate.js");
        self.file(&path, source)
    }

    pub fn ephemeral(self, topic_type: &str, message: &str, schema: impl AsRef<[u8]>) -> Self {
        let path = format!("rules/topics/{topic_type}/ephemeral/{message}/schema.json");
        self.file(&path, schema)
    }

    pub fn notify(self, topic_type: &str, op_type: &str, source: impl AsRef<[u8]>) -> Self {
        self.file(&format!("notifications/{topic_type}/{op_type}.js"), source)
    }

    /// Only for the tool's own page.
    pub fn query(self, name: &str, source: impl AsRef<[u8]>) -> Self {
        self.file(&format!("queries/{name}/index.js"), source)
    }

    /// As `query`.
    pub fn mutation(self, name: &str, source: impl AsRef<[u8]>) -> Self {
        self.file(&format!("mutations/{name}/index.js"), source)
    }

    pub fn query_for_other_tools(
        self,
        name: &str,
        definition: &Value,
        source: impl AsRef<[u8]>,
    ) -> Self {
        let file = format!("queries/{name}/definition.json");
        self.query(name, source).file(&file, definition.to_string())
    }

    pub fn mutation_for_other_tools(
        self,
        name: &str,
        definition: &Value,
        source: impl AsRef<[u8]>,
    ) -> Self {
        let file = format!("mutations/{name}/definition.json");
        self.mutation(name, source)
            .file(&file, definition.to_string())
    }

    /// For the query or mutation in `folder`, such as `queries/list`, to call.
    pub fn external_query(self, folder: &str, name: &str, definition: &Value) -> Self {
        let file = format!("{folder}/external-queries/{name}.json");
        self.file(&file, definition.to_string())
    }

    pub fn external_mutation(self, folder: &str, name: &str, definition: &Value) -> Self {
        let file = format!("{folder}/external-mutations/{name}.json");
        self.file(&file, definition.to_string())
    }

    pub fn scenarios(self, steps: impl AsRef<[u8]>) -> Self {
        self.file(layout::SCENARIOS_PATH, steps)
    }

    pub fn files(self) -> BTreeMap<String, Vec<u8>> {
        self.files
    }

    pub fn bundle(self) -> ToolBundle {
        ToolBundle::new(self.files).expect("a test's paths are inside the tool")
    }

    pub fn compile(self) -> Tool {
        let made = self.bundle().made_by_fictional_author("the author");
        made.compile().expect("a test's tool works")
    }
}

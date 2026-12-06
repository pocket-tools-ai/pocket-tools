use serde_json::{Value, json};

use tool::{BundleError, ToolBundle};

fn tool(name: &str, description: &str, properties: Value) -> Value {
    let required: Vec<&String> = properties
        .as_object()
        .map(|properties| properties.keys().collect())
        .unwrap_or_default();
    json!({
        "name": name,
        "description": description,
        "strict": true,
        "input_schema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

pub fn definitions() -> Value {
    let path = json!({ "type": "string", "description": "Path inside the tool, like app.js or topics/items/topic.json" });
    json!([
        tool(
            "list_files",
            "Lists every file of the tool with its size in bytes.",
            json!({})
        ),
        tool(
            "read_file",
            "Returns the text of one file. Files over 100 KB are libraries and cannot be read.",
            json!({ "path": path }),
        ),
        tool(
            "edit_file",
            "Replaces old_text with new_text in one file. old_text must appear exactly once: include enough surrounding lines to make it unique. Change only the lines that need to change.",
            json!({
                "path": path,
                "old_text": { "type": "string" },
                "new_text": { "type": "string" },
            }),
        ),
        tool(
            "create_file",
            "Creates a new file. Fails if the file already exists: use edit_file to change it.",
            json!({ "path": path, "contents": { "type": "string" } }),
        ),
        tool("delete_file", "Deletes one file.", json!({ "path": path })),
        tool(
            "check",
            "Checks that the tool loads: its manifest, its topic and operation types, every schema, and that every validate and notify file is valid JavaScript. Returns the problems found, or says there are none. Run it after your last edit.",
            json!({}),
        ),
    ])
}

fn text<'a>(input: &'a Value, field: &str) -> &'a str {
    input[field].as_str().unwrap_or_default()
}

/// What the model reads back for one tool call.
/// `check` tells whether the tool still works, for the `check` tool.
pub fn run(
    bundle: &mut ToolBundle,
    check: &dyn Fn(&ToolBundle) -> Vec<String>,
    name: &str,
    input: &Value,
) -> Result<String, String> {
    let done = |result: Result<(), BundleError>| result.map(|()| "Done.".to_string());
    let outcome = match name {
        "list_files" => {
            let lines: Vec<_> = bundle
                .list()
                .iter()
                .map(|file| format!("{} ({} bytes)", file.path, file.bytes))
                .collect();
            Ok(lines.join("\n"))
        }
        "read_file" => bundle.read(text(input, "path")),
        "edit_file" => done(bundle.edit(
            text(input, "path"),
            text(input, "old_text"),
            text(input, "new_text"),
        )),
        "create_file" => done(bundle.create(text(input, "path"), text(input, "contents"))),
        "delete_file" => done(bundle.delete(text(input, "path"))),
        "check" => Ok(check_report(&check(bundle))),
        unknown => return Err(format!("There is no tool called {unknown}.")),
    };
    outcome.map_err(|error| error.to_string())
}

pub fn check_report(problems: &[String]) -> String {
    if problems.is_empty() {
        "No problems: the tool loads.".to_string()
    } else {
        format!("The tool does not load:\n- {}", problems.join("\n- "))
    }
}

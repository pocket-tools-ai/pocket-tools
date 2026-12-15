//! What the coding model may do to the draft: the tools it is offered, and
//! what each does when asked for.

use std::sync::Arc;

use serde_json::{Value, json};
use tool::{GENESIS_PATH, HISTORY_DIR, Tool, ToolBundle};
use tool_fuzzer::{
    Finding,
    report::{self, Report},
};

use crate::{
    blank,
    model::ToolSpec,
    render::{self, CheckReport, Renderer},
    templates::{self, TEMPLATE_NAMES},
};

/// What the draft's own files may weigh together. The app's limits on a
/// version are looser; this keeps a model from filling the phone.
const MAX_DRAFT_BYTES: usize = 4 * 1024 * 1024;
/// The made-up operations are the same on every check, so a problem does not
/// come and go between two of them.
const CHECK_SEED: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The draft may change.
    Change,
    /// Only reading.
    Question,
}

/// The files a request works on. They replace the editor's draft only if
/// the request finishes.
pub(crate) struct Draft {
    pub(crate) files: ToolBundle,
    /// Nothing changed since the check last passed, or since the request
    /// began.
    pub(crate) checked: bool,
}

/// The genesis and the earlier rules are the app's to write: whatever a
/// version's files say, the app puts its own in.
pub(crate) fn kept_by_the_app(path: &str) -> bool {
    path == GENESIS_PATH || path.starts_with(HISTORY_DIR)
}

fn path_schema(description: &str) -> Value {
    json!({
        "type": "object",
        "properties": { "path": { "type": "string", "description": description } },
        "required": ["path"],
    })
}

pub(crate) fn specs(mode: Mode) -> Vec<ToolSpec> {
    let mut specs = vec![
        ToolSpec {
            name: "list_files",
            description: "Lists every file of the tool with its size in bytes.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "read_file",
            description: "Reads one text file of the tool.",
            input_schema: path_schema("Path inside the tool, such as index.html"),
        },
    ];
    if mode == Mode::Question {
        return specs;
    }
    specs.extend([
        ToolSpec {
            name: "start_from_template",
            description: "Only for a tool that is still blank: makes it a copy of a template, a small whole tool of that kind to change into what was asked, and answers its files. It keeps the tool's name and icon. `app`: lists, trackers and everyday tools, made of Framework7 so they look native on the phone; what most tools start as. `game`: something playful drawn on a canvas, with a lobby and turns. `page`: plain HTML and CSS with no libraries, for a simple page that shares little or no data. Each has an AGENTS.md that says how it is built: read it before changing anything.",
            input_schema: json!({
                "type": "object",
                "properties": { "template": { "type": "string", "enum": TEMPLATE_NAMES } },
                "required": ["template"],
            }),
        },
        ToolSpec {
            name: "write_file",
            description: "Writes a whole text file, whether it is new or replaces one. For a small change to a large file use edit_file.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path inside the tool" },
                    "contents": { "type": "string", "description": "The whole file" },
                },
                "required": ["path", "contents"],
            }),
        },
        ToolSpec {
            name: "edit_file",
            description: "Replaces the one place where `old` appears in a file with `new`. `old` must appear exactly once: include enough around the change to make it so.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path inside the tool" },
                    "old": { "type": "string", "description": "Text that is in the file now, exactly once" },
                    "new": { "type": "string", "description": "What takes its place" },
                },
                "required": ["path", "old", "new"],
            }),
        },
        ToolSpec {
            name: "delete_file",
            description: "Removes a file from the tool.",
            input_schema: path_schema("Path inside the tool"),
        },
        ToolSpec {
            name: "check",
            description: "Runs every check the tool must pass before the person can see the change: its files make a tool, its rules compile, its scenarios hold, made-up operations do not trip its rules, and its page loads on a phone-sized screen without errors. Answers { valid, problems, notes, on_screen }: errors on the page are problems; what the layout looks like (text something covers, the page wider than the screen, text cut short, small tap targets) are notes, since some are on purpose; on_screen lists the visible elements with their boxes.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
    ]);
    specs
}

/// Every file the model may see, one per line.
pub(crate) fn listing(files: &ToolBundle) -> String {
    let lines: Vec<String> = files
        .files()
        .iter()
        .map(|(path, contents)| format!("- {path} ({} bytes)", contents.len()))
        .collect();
    lines.join("\n")
}

fn text<'a>(input: &'a Value, name: &str) -> Result<&'a str, String> {
    input
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("`{name}` is missing: it must be text"))
}

fn own_path(input: &Value) -> Result<&str, String> {
    let path = text(input, "path")?;
    if kept_by_the_app(path) {
        return Err(format!(
            "{path} is kept by the app: it can't be read or changed"
        ));
    }
    Ok(path)
}

/// Every check on the draft as the version it would become after `running`,
/// and the draft rendered as it is now, mid-change.
pub(crate) async fn check(
    files: &ToolBundle,
    running: &Arc<Tool>,
    renderer: &dyn Renderer,
) -> CheckReport {
    let next = files.clone().as_version_after(running);
    let checked = tokio::task::spawn_blocking(move || report::check(next, CHECK_SEED));
    let (checked, rendered) = tokio::join!(checked, renderer.render(files));
    let report = checked.unwrap_or_else(|error| {
        Report::refusing(Finding::new(
            "check-crashed",
            "",
            format!("checking the tool failed: {error}"),
        ))
    });
    render::fold(report, rendered)
}

pub(crate) fn told(checked: &CheckReport) -> String {
    serde_json::to_string_pretty(checked).expect("a report is plain data")
}

/// Does what the model asked for. What it answers goes back to the model,
/// as does why it could not be done.
pub(crate) async fn run(
    name: &str,
    input: &Value,
    draft: &mut Draft,
    running: &Arc<Tool>,
    renderer: &dyn Renderer,
    mode: Mode,
) -> Result<String, String> {
    let told_why = |error: tool::BundleError| error.to_string();
    match name {
        "list_files" => return Ok(listing(&draft.files)),
        "read_file" => return draft.files.read(own_path(input)?).map_err(told_why),
        "start_from_template" | "write_file" | "edit_file" | "delete_file" | "check"
            if mode == Mode::Question =>
        {
            return Err("this is a question: nothing can change while it is answered".to_string());
        }
        "check" => {
            let checked = check(&draft.files, running, renderer).await;
            draft.checked = checked.report.valid;
            return Ok(told(&checked));
        }
        "start_from_template" => {
            let name = text(input, "template")?;
            if !blank::is_blank(&draft.files) {
                return Err(
                    "the tool is no longer blank: change it as it is, file by file".to_string(),
                );
            }
            let mut files = templates::template(name).ok_or_else(|| {
                format!(
                    "there is no template called {name}: there are {}",
                    TEMPLATE_NAMES.join(", ")
                )
            })?;
            for naming in blank::NAMING {
                match draft.files.files().get(naming) {
                    Some(kept) => files.insert(naming.to_string(), kept.clone()),
                    None => files.remove(naming),
                };
            }
            draft.files = ToolBundle::new(files).map_err(told_why)?;
            draft.checked = false;
            return Ok(format!(
                "The tool is now a copy of the {name} template. Read AGENTS.md before changing it. Its files:\n{}",
                listing(&draft.files)
            ));
        }
        "write_file" | "edit_file" | "delete_file" => {}
        _ => return Err(format!("there is no tool called {name}")),
    }
    let path = own_path(input)?;
    let before = draft.files.clone();
    match name {
        "write_file" => draft.files.write(path, text(input, "contents")?),
        "edit_file" => draft
            .files
            .edit(path, text(input, "old")?, text(input, "new")?),
        _ => draft.files.delete(path),
    }
    .map_err(told_why)?;
    let bytes: usize = draft.files.files().values().map(Vec::len).sum();
    if bytes > MAX_DRAFT_BYTES {
        draft.files = before;
        return Err(format!(
            "that would make the tool {bytes} bytes; it may weigh {MAX_DRAFT_BYTES}"
        ));
    }
    draft.checked = false;
    Ok("done".to_string())
}

//! What the coding model may do to the draft: every tool it is offered, in
//! one list, and what each does when asked for.

use std::sync::Arc;

use serde_json::{Value, json};
use tool::{Tool, ToolBundle};

use crate::{
    check::{CheckReport, check},
    draft::Draft,
    model::ToolSpec,
    render::Renderer,
    templates::{self, TEMPLATE_NAMES},
    text::{self, OwnPath, TextError},
};

/// What the draft's own files may weigh together. The app's limits on a
/// version are looser; this keeps a model from filling the phone.
const MAX_DRAFT_BYTES: usize = 4 * 1024 * 1024;
const START_IT: &str = "\n\nThe tool is still blank. Start it from the template that suits what is asked with `start_from_template`, read its AGENTS.md, and make it what was asked.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The draft may change.
    Change,
    /// Only reading.
    Question,
}

/// One request's work on a copy of the draft's files, which become the
/// draft's only if the request finishes.
pub(crate) struct Attempt<'a> {
    pub(crate) mode: Mode,
    pub(crate) files: ToolBundle,
    /// Nothing changed since the check last passed, or since the request
    /// began.
    checked: bool,
    /// The version the files are checked as coming after.
    running: &'a Arc<Tool>,
    renderer: &'a dyn Renderer,
}

#[derive(Debug, PartialEq, Eq)]
enum Call {
    ListFiles,
    ReadFile {
        path: OwnPath,
    },
    StartFromTemplate {
        template: String,
    },
    WriteFile {
        path: OwnPath,
        contents: String,
    },
    EditFile {
        path: OwnPath,
        old: String,
        new: String,
    },
    DeleteFile {
        path: OwnPath,
    },
    Check,
}

enum Text {
    Described(&'static str),
    OneOf(&'static [&'static str]),
}

/// Every tool takes text alone, and needs all it takes.
struct Takes {
    name: &'static str,
    text: Text,
}

struct Offered {
    name: &'static str,
    description: &'static str,
    takes: &'static [Takes],
    /// A question is offered the tools that only read.
    reads_only: bool,
    /// Reads what the model gave in the order of `takes`.
    read: fn(Given) -> Result<Call, String>,
}

const fn path(description: &'static str) -> Takes {
    Takes {
        name: "path",
        text: Text::Described(description),
    }
}

static OFFERED: [Offered; 7] = [
    Offered {
        name: "list_files",
        description: "Lists every file of the tool with its size in bytes.",
        takes: &[],
        reads_only: true,
        read: |_| Ok(Call::ListFiles),
    },
    Offered {
        name: "read_file",
        description: "Reads one text file of the tool.",
        takes: &[path("Path inside the tool, such as index.html")],
        reads_only: true,
        read: |mut given| {
            Ok(Call::ReadFile {
                path: given.own_path()?,
            })
        },
    },
    Offered {
        name: "start_from_template",
        description: "Only for a tool that is still blank: makes it a copy of a template, a small whole tool of that kind to change into what was asked, and answers its files. It keeps the tool's name and icon. `app`: lists, trackers and everyday tools, made of Framework7 so they look native on the phone; what most tools start as. `game`: something playful drawn on a canvas, with a lobby and turns. `page`: plain HTML and CSS with no libraries, for a simple page that shares little or no data. Each has an AGENTS.md that says how it is built: read it before changing anything.",
        takes: &[Takes {
            name: "template",
            text: Text::OneOf(&TEMPLATE_NAMES),
        }],
        reads_only: false,
        read: |mut given| {
            Ok(Call::StartFromTemplate {
                template: given.text()?,
            })
        },
    },
    Offered {
        name: "write_file",
        description: "Writes a whole text file, whether it is new or replaces one. For a small change to a large file use edit_file.",
        takes: &[
            path("Path inside the tool"),
            Takes {
                name: "contents",
                text: Text::Described("The whole file"),
            },
        ],
        reads_only: false,
        read: |mut given| {
            Ok(Call::WriteFile {
                path: given.own_path()?,
                contents: given.text()?,
            })
        },
    },
    Offered {
        name: "edit_file",
        description: "Replaces the one place where `old` appears in a file with `new`. `old` must appear exactly once: include enough around the change to make it so.",
        takes: &[
            path("Path inside the tool"),
            Takes {
                name: "old",
                text: Text::Described("Text that is in the file now, exactly once"),
            },
            Takes {
                name: "new",
                text: Text::Described("What takes its place"),
            },
        ],
        reads_only: false,
        read: |mut given| {
            Ok(Call::EditFile {
                path: given.own_path()?,
                old: given.text()?,
                new: given.text()?,
            })
        },
    },
    Offered {
        name: "delete_file",
        description: "Removes a file from the tool.",
        takes: &[path("Path inside the tool")],
        reads_only: false,
        read: |mut given| {
            Ok(Call::DeleteFile {
                path: given.own_path()?,
            })
        },
    },
    Offered {
        name: "check",
        description: "Runs every check the tool must pass before the person can see the change: its files make a tool, its rules compile, its scenarios hold, made-up operations do not trip its rules, and its page loads on a phone-sized screen without errors. Answers { valid, problems, notes, on_screen }: errors on the page are problems; what the layout looks like (text something covers, the page wider than the screen, text cut short, small tap targets) are notes, since some are on purpose; on_screen lists the visible elements with their boxes.",
        takes: &[],
        reads_only: false,
        read: |_| Ok(Call::Check),
    },
];

/// What the model gave one tool, taken in the order the tool takes it.
struct Given<'a> {
    takes: std::slice::Iter<'a, Takes>,
    input: &'a Value,
}

impl Given<'_> {
    fn text(&mut self) -> Result<String, String> {
        let name = (self.takes.next())
            .expect("a tool reads no more than it takes")
            .name;
        let given = self.input.get(name).and_then(Value::as_str);
        let given = given.ok_or_else(|| format!("`{name}` is missing: it must be text"))?;
        Ok(given.to_string())
    }

    fn own_path(&mut self) -> Result<OwnPath, String> {
        OwnPath::parse(&self.text()?).map_err(|refusal| refusal.to_string())
    }
}

impl Offered {
    fn spec(&self) -> ToolSpec {
        let properties: serde_json::Map<String, Value> = (self.takes.iter())
            .map(|taken| {
                let text = match taken.text {
                    Text::Described(description) => {
                        json!({ "type": "string", "description": description })
                    }
                    Text::OneOf(texts) => json!({ "type": "string", "enum": texts }),
                };
                (taken.name.to_string(), text)
            })
            .collect();
        let mut input_schema = json!({ "type": "object", "properties": properties });
        if !self.takes.is_empty() {
            let required: Vec<&str> = self.takes.iter().map(|taken| taken.name).collect();
            input_schema["required"] = json!(required);
        }
        ToolSpec {
            name: self.name,
            description: self.description,
            input_schema,
        }
    }
}

pub(crate) fn specs(mode: Mode) -> Vec<ToolSpec> {
    (OFFERED.iter())
        .filter(|offered| mode == Mode::Change || offered.reads_only)
        .map(Offered::spec)
        .collect()
}

impl Call {
    fn parse(name: &str, input: &Value, mode: Mode) -> Result<Self, String> {
        let offered = OFFERED.iter().find(|offered| offered.name == name);
        let offered = offered.ok_or_else(|| format!("there is no tool called {name}"))?;
        if mode == Mode::Question && !offered.reads_only {
            return Err("this is a question: nothing can change while it is answered".to_string());
        }
        (offered.read)(Given {
            takes: offered.takes.iter(),
            input,
        })
    }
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

fn started_from_template(blank: &ToolBundle, template: &str) -> Result<ToolBundle, String> {
    if !templates::is_blank(blank) {
        return Err("the tool is no longer blank: change it as it is, file by file".to_string());
    }
    let mut files = templates::template(template).ok_or_else(|| {
        format!(
            "there is no template called {template}: there are {}",
            TEMPLATE_NAMES.join(", ")
        )
    })?;
    for naming in templates::NAMING {
        match blank.files().get(naming) {
            Some(kept) => files.insert(naming.to_string(), kept.clone()),
            None => files.remove(naming),
        };
    }
    Ok(ToolBundle::new(files).expect("a template's paths are plain"))
}

impl<'a> Attempt<'a> {
    pub(crate) fn on(draft: &'a Draft, mode: Mode, renderer: &'a dyn Renderer) -> Self {
        Attempt {
            mode,
            files: draft.files().clone(),
            checked: true,
            running: &draft.running,
            renderer,
        }
    }

    /// What a request is sent with: the files there are, and for a change
    /// to a tool that is still blank, how to start it.
    pub(crate) fn as_it_begins(&self) -> String {
        let start_it = match self.mode {
            Mode::Change if templates::is_blank(&self.files) => START_IT,
            _ => "",
        };
        format!(
            "{start_it}\n\nThe tool's files now:\n{}",
            listing(&self.files)
        )
    }

    async fn check(&mut self) -> CheckReport {
        let checked = check(&self.files, self.running, self.renderer).await;
        self.checked = checked.report.valid;
        checked
    }

    /// The check's report, unless what the attempt changed passes it.
    pub(crate) async fn failing_check(&mut self) -> Option<CheckReport> {
        if self.checked {
            return None;
        }
        let checked = self.check().await;
        (!self.checked).then_some(checked)
    }

    /// Does what the model asked for. What it answers goes back to the
    /// model, as does why it could not be done.
    pub(crate) async fn run(&mut self, name: &str, input: &Value) -> Result<String, String> {
        let told_why = |error: TextError| error.to_string();
        let changed = match Call::parse(name, input, self.mode)? {
            Call::ListFiles => return Ok(listing(&self.files)),
            Call::ReadFile { path } => return text::read(&self.files, &path).map_err(told_why),
            Call::Check => return Ok(self.check().await.told()),
            Call::StartFromTemplate { template } => {
                self.files = started_from_template(&self.files, &template)?;
                self.checked = false;
                return Ok(format!(
                    "The tool is now a copy of the {template} template. Read AGENTS.md before changing it. Its files:\n{}",
                    listing(&self.files)
                ));
            }
            Call::WriteFile { path, contents } => text::written(&self.files, &path, &contents),
            Call::EditFile { path, old, new } => {
                text::edited(&self.files, &path, &old, &new).map_err(told_why)?
            }
            Call::DeleteFile { path } => text::deleted(&self.files, &path).map_err(told_why)?,
        };
        let bytes: usize = changed.files().values().map(Vec::len).sum();
        if bytes > MAX_DRAFT_BYTES {
            return Err(format!(
                "that would make the tool {bytes} bytes; it may weigh {MAX_DRAFT_BYTES}"
            ));
        }
        self.files = changed;
        self.checked = false;
        Ok("done".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_reads_all_it_takes_and_no_more() {
        for offered in &OFFERED {
            let input: serde_json::Map<String, Value> = (offered.takes.iter())
                .map(|taken| (taken.name.to_string(), json!("x")))
                .collect();
            let mut takes = offered.takes.iter();
            let read = (offered.read)(Given {
                takes: takes.clone(),
                input: &Value::Object(input),
            });
            assert!(read.is_ok(), "{}: {read:?}", offered.name);
            let nothing = (offered.read)(Given {
                takes: takes.clone(),
                input: &json!({}),
            });
            assert_eq!(nothing.is_err(), takes.next().is_some(), "{}", offered.name);
        }
    }

    #[test]
    fn a_question_is_offered_no_tool_that_changes() {
        let offered: Vec<&str> = specs(Mode::Question).iter().map(|spec| spec.name).collect();
        assert_eq!(offered, ["list_files", "read_file"]);
        assert_eq!(
            Call::parse("check", &json!({}), Mode::Question),
            Err("this is a question: nothing can change while it is answered".to_string())
        );
        assert_eq!(
            Call::parse("check", &json!({}), Mode::Change),
            Ok(Call::Check)
        );
    }

    #[test]
    fn the_model_is_given_what_each_tool_takes() {
        let specs = specs(Mode::Change);
        assert_eq!(
            specs[0].input_schema,
            json!({ "type": "object", "properties": {} })
        );
        assert_eq!(
            specs[2].input_schema,
            json!({
                "type": "object",
                "properties": { "template": { "type": "string", "enum": ["app", "game", "page"] } },
                "required": ["template"],
            })
        );
        assert_eq!(
            specs[4].input_schema,
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path inside the tool" },
                    "old": { "type": "string", "description": "Text that is in the file now, exactly once" },
                    "new": { "type": "string", "description": "What takes its place" },
                },
                "required": ["path", "old", "new"],
            })
        );
    }
}

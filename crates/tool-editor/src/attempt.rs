//! One request's work on a copy of the draft's files, as the coding agent
//! asks for it: what it may read and do to them, each answered in words it
//! reads. The files become the draft's only if the request finishes.

use std::collections::BTreeSet;

use tool::{NetworkId, Problem, Tool, ToolBundle, is_kept_by_the_app};

use crate::{
    changed_tools::{ChangedTool, ChangedTools, OtherTool, still_to_make, with_changes},
    check::check,
    draft::{Began, Draft, own_files},
    merge::Conflict,
    naming::{Naming, renamed},
    render::PageShown,
    templates::{self, Template},
    text::{self, OwnPath, TextError},
};

pub const INSTRUCTIONS: &str = include_str!("instructions.md");
/// What the draft's own files may weigh together. The app's limits on a
/// version are looser; this keeps a model from filling the phone.
const MAX_DRAFT_BYTES: usize = 4 * 1024 * 1024;
const START_IT: &str = include_str!("requests/start_it.md").trim_ascii_end();
const NAME_IT: &str = include_str!("requests/name_it.md").trim_ascii_end();
const DESCRIBE: &str = include_str!("requests/describe.md").trim_ascii_end();
const RESOLVE: &str = include_str!("requests/resolve.md").trim_ascii_end();
const CHECK_FAILS: &str = include_str!("requests/check_fails.md").trim_ascii_end();

/// What the coding agent is asked to do with the tool.
pub enum Request<'a> {
    Change(&'a str),
    Question(&'a str),
    /// Tell the author what a change request made on `base` does, from what
    /// it changes: never from what whoever asked says it does.
    Describe {
        base: &'a ToolBundle,
        requested: &'a ToolBundle,
    },
    /// Bring a change request's side of each conflicting file into the
    /// draft, keeping what changed in the tool since.
    Resolve(&'a [Conflict]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Change,
    /// Only reading.
    Question,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum AttemptError {
    #[error(transparent)]
    Text(#[from] TextError),
    #[error("this is a question: nothing can change while it is answered")]
    AQuestion,
    #[error(transparent)]
    Manifest(#[from] Problem),
    #[error("the tool is no longer blank: change it as it is, file by file")]
    NoLongerBlank,
    #[error("that would make the tool {0} bytes; it may weigh {MAX_DRAFT_BYTES}")]
    TooHeavy(usize),
    #[error("{0} is not one of the person's other tools: list_tools says which there are")]
    NoSuchTool(NetworkId),
    #[error(
        "in another tool only new functions/<name>/ folders, scenarios.json and AGENTS.md can be written, not {0}"
    )]
    NotWhileEditingAnother(String),
    #[error(
        "that tool already has functions/{0}, and others may call it as it is: add another function beside it"
    )]
    AlreadyHasFunction(String),
    #[error("there is no functions/{0} that works: check says what is wrong with it")]
    NoSuchFunction(String),
}

pub struct Attempt {
    mode: Mode,
    files: ToolBundle,
    /// The rest of the person's tools, as they are on this device.
    other_tools: Vec<OtherTool>,
    /// Those of them that this changes.
    changed_tools: ChangedTools,
    /// What the draft was called when the request began.
    was_called: String,
    /// Nothing changed since the check last passed, or since the request
    /// began.
    checked: bool,
    began: Began,
}

/// A file as the model is shown it: text, cut short past what is worth
/// reading.
fn shown(contents: Option<&Vec<u8>>) -> String {
    const MAX_SHOWN_BYTES: usize = 20_000;
    let Some(bytes) = contents else {
        return "(no such file)".to_string();
    };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_SHOWN_BYTES)]);
    if bytes.len() > MAX_SHOWN_BYTES {
        format!(
            "```\n{text}\n(… {} more bytes)\n```",
            bytes.len() - MAX_SHOWN_BYTES
        )
    } else {
        format!("```\n{text}\n```")
    }
}

/// Refuses what can't be changed of `tool` while another is edited. It can
/// be given functions it did not have, and what goes with them: how it says
/// it is built, and what its rules are meant to accept. For the rest, it has
/// an editor of its own.
fn check_can_change_from_another(tool: &Tool, path: &str) -> Result<(), AttemptError> {
    if path == "AGENTS.md" || path == "scenarios.json" {
        return Ok(());
    }
    let in_functions = path.strip_prefix("functions/");
    let Some((name, _)) = in_functions.and_then(|inside| inside.split_once('/')) else {
        return Err(AttemptError::NotWhileEditingAnother(path.to_string()));
    };
    let folder = format!("functions/{name}/");
    let mut had = tool.bundle().files().keys();
    if had.any(|had| had.starts_with(&folder)) {
        return Err(AttemptError::AlreadyHasFunction(name.to_string()));
    }
    Ok(())
}

/// Every file the model may see, one per line.
fn list_of_files(files: &ToolBundle) -> String {
    let lines: Vec<String> = files
        .files()
        .iter()
        .filter(|(path, _)| !is_kept_by_the_app(path))
        .map(|(path, contents)| format!("- {path} ({} bytes)", contents.len()))
        .collect();
    lines.join("\n")
}

/// A line for each tool, then one for each function it has or calls.
fn list_of_tools(tools: &[OtherTool]) -> String {
    let mut lines = Vec::new();
    for OtherTool { tool, is_mine } in tools {
        let author = if *is_mine {
            "the person made it"
        } else {
            "someone else made it"
        };
        let (tool_id, name) = (tool.network_id(), tool.name());
        lines.push(format!("- {tool_id} \"{name}\" ({author})"));
        for (name, function) in tool.functions() {
            let description = &function.definition.description;
            lines.push(format!("  - has functions/{name}: {description}"));
        }
        for (name, definition) in tool.external_functions() {
            let description = &definition.description;
            lines.push(format!(
                "  - calls external-functions/{name}.json: {description}"
            ));
        }
    }
    lines.join("\n")
}

impl Request<'_> {
    fn mode(&self) -> Mode {
        match self {
            Request::Change(_) | Request::Resolve(_) => Mode::Change,
            Request::Question(_) | Request::Describe { .. } => Mode::Question,
        }
    }

    /// What the model is first told, before the files there are.
    fn asked(&self, draft: &Draft) -> String {
        match self {
            Request::Change(request) => {
                let mut asked = format!("Change request: {request}");
                if draft.has_placeholder_name() {
                    asked.push_str(&format!("\n\n{NAME_IT}"));
                }
                asked
            }
            Request::Question(question) => format!("Question: {question}"),
            Request::Describe { base, requested } => {
                let mut asked = String::from(DESCRIBE);
                let (was, asks) = (base.files(), requested.files());
                let paths: BTreeSet<&String> = was.keys().chain(asks.keys()).collect();
                for path in paths.into_iter().filter(|path| !is_kept_by_the_app(path)) {
                    if was.get(path) != asks.get(path) {
                        asked.push_str(&format!(
                            "\n\n## {path}\n\nAs it was:\n{}\n\nAs they would have it:\n{}",
                            shown(was.get(path)),
                            shown(asks.get(path)),
                        ));
                    }
                }
                asked
            }
            Request::Resolve(conflicts) => {
                let mut asked = String::from(RESOLVE);
                for conflict in *conflicts {
                    asked.push_str(&format!(
                        "\n\n## {}\n\nAs it was when they made their change:\n{}\n\nAs the tool has it now, which is the draft's:\n{}\n\nAs their change has it:\n{}",
                        conflict.path,
                        shown(conflict.base.as_ref()),
                        shown(conflict.newest.as_ref()),
                        shown(conflict.request.as_ref()),
                    ));
                }
                asked
            }
        }
    }
}

fn started_from_template(
    blank: &ToolBundle,
    template: Template,
) -> Result<ToolBundle, AttemptError> {
    if !templates::is_blank(blank) {
        return Err(AttemptError::NoLongerBlank);
    }
    // All of the template but what it is called, which is what the tool is.
    let template = ToolBundle::new(template.files()).expect("a template's paths are plain");
    let mut files = Naming::of(&template)?.rest;
    files.extend(Naming::of(blank)?.naming);
    Ok(ToolBundle::new(files).expect("every path came from a bundle"))
}

impl Attempt {
    /// Begins `request` on a copy of the draft's files, and gives what the
    /// model is first told of it: the request, the files there are, and for
    /// a change to a tool that is still blank, how to start it.
    pub fn begin(draft: &Draft, other_tools: Vec<OtherTool>, request: Request) -> (Self, String) {
        let attempt = Attempt {
            mode: request.mode(),
            files: draft.files().clone(),
            changed_tools: still_to_make(&draft.changed_tools, &other_tools),
            other_tools,
            was_called: draft.name(),
            checked: true,
            began: draft.began.clone(),
        };
        let files = format!(
            "\n\nThe tool's files now:\n{}",
            list_of_files(&attempt.files)
        );
        let begins = match attempt.mode {
            Mode::Change if templates::is_blank(&attempt.files) => {
                format!("\n\n{START_IT}{files}")
            }
            _ => files,
        };
        let to_make_again = match attempt.mode {
            Mode::Change => attempt.changes_to_make_again(draft),
            Mode::Question => String::new(),
        };
        let asked = request.asked(draft);
        (attempt, format!("{asked}{to_make_again}{begins}"))
    }

    /// What the draft changed in other tools and is not here any more, for the
    /// model to know.
    fn changes_to_make_again(&self, draft: &Draft) -> String {
        let gone = draft.changed_tools.iter();
        let gone = gone.filter(|(tool_id, _)| !self.changed_tools.contains_key(tool_id));
        gone.map(|(tool_id, changed)| {
            let name = changed.before().tool.name();
            format!(
                "\n\nWhat was changed in the tool {tool_id} \"{name}\" for this one is gone: that tool changed in the same place since, or is not there any more. Look at what it has now, and make what this one still needs of it again."
            )
        })
        .collect()
    }

    /// The person's other tools, with the functions each has and calls.
    pub fn list_tools(&self) -> String {
        if self.other_tools.is_empty() {
            return "The person has no other tools.".to_string();
        }
        list_of_tools(&with_changes(&self.other_tools, &self.changed_tools))
    }

    fn other_tool(&self, tool_id: NetworkId) -> Result<&OtherTool, AttemptError> {
        let mut other_tools = self.other_tools.iter();
        let found = other_tools.find(|other| other.tool.network_id() == tool_id);
        found.ok_or(AttemptError::NoSuchTool(tool_id))
    }

    /// The files of the tool being edited, or of `other_tool`.
    fn files_of(&self, other_tool: Option<NetworkId>) -> Result<&ToolBundle, AttemptError> {
        let Some(tool_id) = other_tool else {
            return Ok(&self.files);
        };
        match self.changed_tools.get(&tool_id) {
            Some(changed) => Ok(changed.files()),
            None => Ok(self.other_tool(tool_id)?.tool.bundle()),
        }
    }

    pub fn list_files(&self, other_tool: Option<NetworkId>) -> Result<String, AttemptError> {
        Ok(list_of_files(self.files_of(other_tool)?))
    }

    pub fn read_file(
        &self,
        other_tool: Option<NetworkId>,
        path: &str,
    ) -> Result<String, AttemptError> {
        Ok(text::read(
            self.files_of(other_tool)?,
            &OwnPath::parse(path)?,
        )?)
    }

    /// Answers the files it starts with.
    pub fn start_from_template(&mut self, template: Template) -> Result<String, AttemptError> {
        self.refuse_in_a_question()?;
        self.files = started_from_template(&self.files, template)?;
        self.checked = false;
        Ok(format!(
            "The tool is now a copy of the {} template. Read AGENTS.md before changing it. Its files:\n{}",
            template.folder(),
            list_of_files(&self.files)
        ))
    }

    /// The file is written whether it is new or replaces one.
    pub fn write_file(
        &mut self,
        other_tool: Option<NetworkId>,
        path: &str,
        contents: &str,
    ) -> Result<(), AttemptError> {
        self.change(other_tool, path, |files, path| {
            Ok(text::written(files, path, contents))
        })
    }

    /// Replaces the one place where `old` appears, so an edit can never land
    /// somewhere its author did not look at.
    pub fn edit_file(
        &mut self,
        other_tool: Option<NetworkId>,
        path: &str,
        old: &str,
        new: &str,
    ) -> Result<(), AttemptError> {
        self.change(other_tool, path, |files, path| {
            text::edited(files, path, old, new)
        })
    }

    pub fn delete_file(
        &mut self,
        other_tool: Option<NetworkId>,
        path: &str,
    ) -> Result<(), AttemptError> {
        self.change(other_tool, path, text::deleted)
    }

    fn change(
        &mut self,
        other_tool: Option<NetworkId>,
        path: &str,
        change: impl FnOnce(&ToolBundle, &OwnPath) -> Result<ToolBundle, TextError>,
    ) -> Result<(), AttemptError> {
        self.refuse_in_a_question()?;
        if let Some(tool_id) = other_tool {
            check_can_change_from_another(&self.other_tool(tool_id)?.tool, path)?;
        }
        let changed = change(self.files_of(other_tool)?, &OwnPath::parse(path)?)?;
        let changed = own_files(&changed);
        let bytes: usize = changed.files().values().map(Vec::len).sum();
        if bytes > MAX_DRAFT_BYTES {
            return Err(AttemptError::TooHeavy(bytes));
        }
        match other_tool {
            None => self.files = changed,
            Some(tool_id) => {
                let before = self.other_tool(tool_id)?.clone();
                match ChangedTool::new(before, &changed) {
                    Some(changed) => self.changed_tools.insert(tool_id, changed),
                    None => self.changed_tools.remove(&tool_id),
                };
            }
        }
        self.checked = false;
        Ok(())
    }

    fn refuse_in_a_question(&self) -> Result<(), AttemptError> {
        match self.mode {
            Mode::Change => Ok(()),
            Mode::Question => Err(AttemptError::AQuestion),
        }
    }

    pub fn files(&self) -> &ToolBundle {
        &self.files
    }

    /// The version that the tool being edited, or `other_tool`, would have
    /// next, for its code to be tried.
    pub fn next_version(&self, other_tool: Option<NetworkId>) -> Result<ToolBundle, AttemptError> {
        let Some(tool_id) = other_tool else {
            return Ok(self.began.next_version(self.files.clone()));
        };
        match self.changed_tools.get(&tool_id) {
            Some(changed) => Ok(changed.next_version()),
            None => Ok(self.other_tool(tool_id)?.tool.bundle().clone()),
        }
    }

    pub fn is_unchecked(&self) -> bool {
        !self.checked
    }

    /// Runs every check a tool must pass, with `page`, what the interface
    /// found when it rendered the files as they are now, and answers what
    /// came of it.
    pub async fn check(&mut self, page: PageShown) -> Result<String, AttemptError> {
        self.refuse_in_a_question()?;
        let next = self.began.next_version(self.files.clone());
        let before = self.began.tool().clone();
        let checked = check(before, next, &self.other_tools, &self.changed_tools, page);
        let checked = checked.await;
        self.checked = checked.report.valid();
        Ok(checked.told())
    }

    /// What to tell the model when what it changed does not pass the check;
    /// nothing if it passes, or nothing changed.
    pub async fn failing_check(&mut self, page: PageShown) -> Result<Option<String>, AttemptError> {
        if self.checked {
            return Ok(None);
        }
        let told = self.check(page).await?;
        Ok((!self.checked).then(|| format!("{CHECK_FAILS}\n{told}")))
    }

    /// The request finished: its files become the draft's, called
    /// `called_meanwhile` if the person gave the draft another name while it
    /// ran, whatever the request calls it. Says whether the draft is other
    /// than before.
    pub fn commit(
        &self,
        draft: &mut Draft,
        called_meanwhile: Option<&str>,
    ) -> Result<bool, Problem> {
        // The model names a tool by writing its manifest alone: the letter of
        // the icon follows here.
        let named = self.files.manifest()?.name;
        let name = called_meanwhile.unwrap_or(&named);
        let files = if named == self.was_called && name == named {
            self.files.clone()
        } else {
            renamed(&self.files, &self.was_called, name)?
        };
        let changed_tools = match self.mode {
            Mode::Change => self.changed_tools.clone(),
            // Also those that can't be saved as they are, which saving says.
            Mode::Question => draft.changed_tools.clone(),
        };
        Ok(draft.becomes(files, changed_tools))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_no_template_but_the_ones_offered() {
        let refused = serde_json::from_value::<Template>(serde_json::json!("../crates"));
        assert!(
            refused
                .unwrap_err()
                .to_string()
                .contains("`app`, `game`, `page`")
        );
    }
}

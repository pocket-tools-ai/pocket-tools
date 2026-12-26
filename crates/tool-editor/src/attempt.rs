//! One request's work on a copy of the draft's files, as the coding agent
//! asks for it: what it may read and do to them, each answered in words it
//! reads. The files become the draft's only if the request finishes.

use std::collections::{BTreeMap, BTreeSet};

use tool::{MANIFEST_PATH, Problem, ToolBundle, ToolId, is_written_only_by_the_app};

use crate::{
    blank,
    changed_tools::{ChangedTool, OtherTool, rebase_changes_onto_current_tools, with_changes},
    check::check,
    draft::{Draft, own_files},
    merge::Conflict,
    naming::{SplitFiles, renamed},
    only_adds::{NotAnAddition, check_only_adds},
    render::RenderOutcome,
    text::{self, OwnPath, TextError},
};

pub const INSTRUCTIONS: &str = include_str!("instructions.md");
/// What the draft's own files may weigh together. The app's limits on a
/// version are looser; this keeps a model from filling the phone.
pub const MAX_DRAFT_BYTES: usize = 8 * 1024 * 1024;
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
    CannotChangeInAQuestion,
    #[error(transparent)]
    Manifest(#[from] Problem),
    #[error(
        "the tool has its own {0} already, and nothing was copied: name other files in `paths`, another place in `to`, or read it and bring over what the tool needs with edit_file"
    )]
    FileAlreadyExists(String),
    #[error("that would make the tool {0} bytes; it may weigh {MAX_DRAFT_BYTES}")]
    TooHeavy(usize),
    #[error("{0} is not one of the person's other tools: list_tools says which there are")]
    NoSuchTool(ToolId),
    #[error(transparent)]
    NotAnAddition(#[from] NotAnAddition),
    #[error("there is no functions/{0} that works: check says what is wrong with it")]
    NoSuchFunction(String),
}

pub struct Attempt {
    mode: Mode,
    draft: Draft,
    /// The rest of the person's tools, as they are on this device.
    other_tools: Vec<OtherTool>,
    /// What the draft was called when the request began.
    name_at_start: String,
    /// Nothing changed since the check last passed, or since the request
    /// began.
    checked: bool,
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

/// Every file the model may see, one per line.
fn list_of_files(files: &ToolBundle) -> String {
    let lines: Vec<String> = files
        .files()
        .iter()
        .filter(|(path, _)| !is_written_only_by_the_app(path))
        .map(|(path, contents)| format!("- {path} ({} bytes)", contents.len()))
        .collect();
    lines.join("\n")
}

/// A line for each tool, then one for each function it has or calls.
fn list_of_tools(tools: &[OtherTool]) -> String {
    let mut lines = Vec::new();
    for OtherTool { tool, is_author } in tools {
        let author = if *is_author {
            "the person made it"
        } else {
            "someone else made it"
        };
        let (tool_id, name) = (tool.id(), tool.name());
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
                if draft.has_placeholder_name {
                    asked.push_str(&format!("\n\n{NAME_IT}"));
                }
                asked
            }
            Request::Question(question) => format!("Question: {question}"),
            Request::Describe { base, requested } => {
                let mut asked = String::from(DESCRIBE);
                let (was, asks) = (base.files(), requested.files());
                let paths: BTreeSet<&String> = was.keys().chain(asks.keys()).collect();
                for path in paths
                    .into_iter()
                    .filter(|path| !is_written_only_by_the_app(path))
                {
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

fn refuse_too_heavy(files: &ToolBundle) -> Result<(), AttemptError> {
    let bytes: usize = files.files().values().map(Vec::len).sum();
    if bytes > MAX_DRAFT_BYTES {
        return Err(AttemptError::TooHeavy(bytes));
    }
    Ok(())
}

/// Whoever made the files chose their paths.
fn bundle_of(files: BTreeMap<String, Vec<u8>>) -> Result<ToolBundle, AttemptError> {
    for path in files.keys() {
        if !tool::is_plain_relative_path(path) {
            return Err(TextError::OutsideTheTool(path.clone()).into());
        }
    }
    Ok(ToolBundle::new(files).expect("every path is plain"))
}

/// `copied` called as `blank` is.
fn renamed_copy(blank: &ToolBundle, copied: &ToolBundle) -> Result<ToolBundle, AttemptError> {
    let mut files = SplitFiles::split_off_manifest_and_icon(copied)?.other_files;
    files.extend(SplitFiles::split_off_manifest_and_icon(blank)?.manifest_and_icon);
    Ok(ToolBundle::new(files).expect("every path came from a bundle"))
}

impl Attempt {
    /// Begins `request` on a copy of the draft's files, and gives what the
    /// model is first told of it: the request, the files there are, and for
    /// a change to a tool that is still blank, how to start it.
    pub fn begin(draft: &Draft, other_tools: Vec<OtherTool>, request: Request) -> (Self, String) {
        let changed_tools = rebase_changes_onto_current_tools(&draft.changed_tools, &other_tools);
        let attempt = Attempt {
            mode: request.mode(),
            draft: Draft {
                changed_tools,
                ..draft.clone()
            },
            other_tools,
            name_at_start: draft.name(),
            checked: true,
        };
        let files = format!(
            "\n\nThe tool's files now:\n{}",
            list_of_files(&attempt.draft.files)
        );
        let begins = match attempt.mode {
            Mode::Change if blank::is_blank(&attempt.draft.files) => {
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
        let gone = gone.filter(|(tool_id, _)| !self.draft.changed_tools.contains_key(tool_id));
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
        list_of_tools(&with_changes(&self.other_tools, &self.draft.changed_tools))
    }

    fn other_tool(&self, tool_id: ToolId) -> Result<&OtherTool, AttemptError> {
        let mut other_tools = self.other_tools.iter();
        let found = other_tools.find(|other| other.tool.id() == tool_id);
        found.ok_or(AttemptError::NoSuchTool(tool_id))
    }

    /// The files of the tool being edited, or of `other_tool`.
    fn files_of(&self, other_tool: Option<ToolId>) -> Result<&ToolBundle, AttemptError> {
        let Some(tool_id) = other_tool else {
            return Ok(&self.draft.files);
        };
        match self.draft.changed_tools.get(&tool_id) {
            Some(changed) => Ok(changed.files()),
            None => Ok(self.other_tool(tool_id)?.tool.bundle()),
        }
    }

    pub fn list_files(&self, other_tool: Option<ToolId>) -> Result<String, AttemptError> {
        Ok(list_of_files(self.files_of(other_tool)?))
    }

    pub fn read_file(
        &self,
        other_tool: Option<ToolId>,
        path: &str,
    ) -> Result<String, AttemptError> {
        Ok(text::read(
            self.files_of(other_tool)?,
            &OwnPath::parse(path)?,
        )?)
    }

    /// Adds files made elsewhere to the tool, all of them or none: none if the
    /// tool has another in the place of one. A blank tool has nothing worth
    /// keeping but its name and icon, so it takes them over the rest.
    pub fn add_copied_files(
        &mut self,
        copied: BTreeMap<String, Vec<u8>>,
    ) -> Result<String, AttemptError> {
        self.check_may_change_files()?;
        let copied = own_files(&bundle_of(copied)?);
        let is_blank = blank::is_blank(&self.draft.files);
        let files = if is_blank && copied.files().contains_key(MANIFEST_PATH) {
            renamed_copy(&self.draft.files, &copied)?
        } else {
            let mut files = self.draft.files.files().clone();
            for (path, contents) in copied.files() {
                match files.insert(path.clone(), contents.clone()) {
                    Some(own) if own != *contents && !is_blank => {
                        return Err(AttemptError::FileAlreadyExists(path.clone()));
                    }
                    _ => {}
                }
            }
            ToolBundle::new(files).expect("every path came from a bundle")
        };
        self.replace_files(files)?;
        Ok(format!(
            "Copied. The tool's files:\n{}",
            list_of_files(&self.draft.files)
        ))
    }

    fn replace_files(&mut self, files: ToolBundle) -> Result<(), AttemptError> {
        refuse_too_heavy(&files)?;
        self.draft.files = files;
        self.checked = false;
        Ok(())
    }

    /// The file is written whether it is new or replaces one.
    pub fn write_file(
        &mut self,
        other_tool: Option<ToolId>,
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
        other_tool: Option<ToolId>,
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
        other_tool: Option<ToolId>,
        path: &str,
    ) -> Result<(), AttemptError> {
        self.change(other_tool, path, text::deleted)
    }

    fn change(
        &mut self,
        other_tool: Option<ToolId>,
        path: &str,
        change: impl FnOnce(&ToolBundle, &OwnPath) -> Result<ToolBundle, TextError>,
    ) -> Result<(), AttemptError> {
        self.check_may_change_files()?;
        let changed = change(self.files_of(other_tool)?, &OwnPath::parse(path)?)?;
        let changed = own_files(&changed);
        if let Some(tool_id) = other_tool {
            let before = self.other_tool(tool_id)?.tool.bundle();
            check_only_adds(before, &changed, path)?;
        }
        refuse_too_heavy(&changed)?;
        match other_tool {
            None => self.draft.files = changed,
            Some(tool_id) => {
                let before = self.other_tool(tool_id)?.clone();
                match ChangedTool::new(before, &changed) {
                    Some(changed) => self.draft.changed_tools.insert(tool_id, changed),
                    None => self.draft.changed_tools.remove(&tool_id),
                };
            }
        }
        self.checked = false;
        Ok(())
    }

    fn check_may_change_files(&self) -> Result<(), AttemptError> {
        match self.mode {
            Mode::Change => Ok(()),
            Mode::Question => Err(AttemptError::CannotChangeInAQuestion),
        }
    }

    pub fn files(&self) -> &ToolBundle {
        &self.draft.files
    }

    /// The version that the tool being edited, or `other_tool`, would have
    /// next, for its code to be tried.
    pub fn next_version(&self, other_tool: Option<ToolId>) -> Result<ToolBundle, AttemptError> {
        let Some(tool_id) = other_tool else {
            return Ok(self.draft.next_version());
        };
        match self.draft.changed_tools.get(&tool_id) {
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
    pub async fn check(&mut self, page: RenderOutcome) -> Result<String, AttemptError> {
        self.check_may_change_files()?;
        let next = self.draft.next_version();
        let before = self.draft.base.tool().clone();
        let checked = check(
            before,
            next,
            &self.other_tools,
            &self.draft.changed_tools,
            page,
        );
        let checked = checked.await;
        self.checked = checked.report.valid();
        Ok(checked.to_json_for_model())
    }

    /// What to tell the model when what it changed does not pass the check;
    /// nothing if it passes, or nothing changed.
    pub async fn failing_check(
        &mut self,
        page: RenderOutcome,
    ) -> Result<Option<String>, AttemptError> {
        if self.checked {
            return Ok(None);
        }
        let told = self.check(page).await?;
        Ok((!self.checked).then(|| format!("{CHECK_FAILS}\n{told}")))
    }

    /// The request finished: its files become the draft's, called
    /// `name_given_meanwhile` if the person gave the draft another name while it
    /// ran, whatever the request calls it. Says whether the draft is other
    /// than before.
    pub fn commit(
        &self,
        draft: &mut Draft,
        name_given_meanwhile: Option<&str>,
    ) -> Result<bool, Problem> {
        // The model names a tool by writing its manifest alone: the letter of
        // the icon follows here.
        let named = self.draft.files.manifest()?.name;
        let name = name_given_meanwhile.unwrap_or(&named);
        let files = if named == self.name_at_start && name == named {
            self.draft.files.clone()
        } else {
            renamed(&self.draft.files, &self.name_at_start, name)?
        };
        let changed_tools = match self.mode {
            Mode::Change => self.draft.changed_tools.clone(),
            // Also those that can't be saved as they are, which saving says.
            Mode::Question => draft.changed_tools.clone(),
        };
        Ok(draft.replace_files_and_changed_tools(files, changed_tools))
    }
}

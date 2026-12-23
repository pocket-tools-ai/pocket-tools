//! One request's work on a copy of the draft's files, as the coding agent
//! asks for it: what it may read and do to them, each answered in words it
//! reads. The files become the draft's only if the request finishes.

use std::collections::BTreeSet;

use tool::{ToolBundle, is_a_rule, is_kept_by_the_app, tool_name};

use crate::{
    check::check,
    draft::{Began, Draft},
    merge::Conflict,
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
const COMBINE: &str = include_str!("requests/combine.md").trim_ascii_end();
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
        /// What it was called and what they would call it, if they would
        /// have it called something else.
        renamed: Option<(&'a str, &'a str)>,
    },
    /// Bring a change request's side of each conflicting file into the
    /// draft, keeping what changed in the tool since.
    Resolve(&'a [Conflict]),
    /// Bring what a person made theirs of the tool, on `base`, onto the
    /// author's version since, `newest`: what could be brought over by
    /// itself is in the draft.
    Combine {
        asked: &'a [String],
        base: &'a ToolBundle,
        newest: &'a ToolBundle,
        conflicts: &'a [Conflict],
    },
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
    #[error("a tool can't be called that")]
    NotAName,
    #[error("the tool is no longer blank: change it as it is, file by file")]
    NoLongerBlank,
    #[error("that would make the tool {0} bytes; it may weigh {MAX_DRAFT_BYTES}")]
    TooHeavy(usize),
}

pub struct Attempt {
    mode: Mode,
    files: ToolBundle,
    /// What the tool is to be called, if this names it.
    name: Option<String>,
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

/// Every file the model may see, one per line.
fn listing(files: &ToolBundle) -> String {
    let lines: Vec<String> = files
        .files()
        .iter()
        .map(|(path, contents)| format!("- {path} ({} bytes)", contents.len()))
        .collect();
    lines.join("\n")
}

/// Every file that differs between two bundles and `counts`, as it is in
/// each.
fn differences(
    (was, before): (&str, &ToolBundle),
    (is, after): (&str, &ToolBundle),
    counts: impl Fn(&str) -> bool,
) -> String {
    let (before, after) = (before.files(), after.files());
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let mut told = String::new();
    for path in paths.into_iter().filter(|path| counts(path)) {
        if before.get(path) != after.get(path) {
            told.push_str(&format!(
                "\n\n## {path}\n\n{was}:\n{}\n\n{is}:\n{}",
                shown(before.get(path)),
                shown(after.get(path)),
            ));
        }
    }
    told
}

impl Request<'_> {
    fn mode(&self) -> Mode {
        match self {
            Request::Change(_) | Request::Resolve(_) | Request::Combine { .. } => Mode::Change,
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
            Request::Describe {
                base,
                requested,
                renamed,
            } => {
                let mut asked = String::from(DESCRIBE);
                if let Some((was, asks)) = renamed {
                    asked.push_str(&format!(
                        "\n\n## The tool's name\n\nAs it was: {was}\n\nAs they would have it: {asks}"
                    ));
                }
                asked.push_str(&differences(
                    ("As it was", base),
                    ("As they would have it", requested),
                    |path| !is_kept_by_the_app(path),
                ));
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
            Request::Combine {
                asked: wanted,
                base,
                newest,
                conflicts,
            } => {
                let mut asked = String::from(COMBINE);
                if !wanted.is_empty() {
                    asked.push_str("\n\n## What the person had asked for\n");
                    for request in *wanted {
                        asked.push_str(&format!("\n- {request}"));
                    }
                }
                asked.push_str(&differences(
                    ("As it was", base),
                    ("As it is now", newest),
                    is_a_rule,
                ));
                for conflict in *conflicts {
                    asked.push_str(&format!(
                        "\n\n## {}\n\nAs it was when they made it theirs:\n{}\n\nAs the author has it now, which is the draft's:\n{}\n\nAs the person's own has it:\n{}",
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
    let icon = blank.icon().expect("a blank tool has its icon");
    let icon = String::from_utf8_lossy(icon).into_owned();
    let files = ToolBundle::new(template.files()).expect("a template's paths are plain");
    Ok(files.with_icon(icon))
}

impl Attempt {
    /// Begins `request` on a copy of the draft's files, and gives what the
    /// model is first told of it: the request, the files there are, and for
    /// a change to a tool that is still blank, how to start it.
    pub fn begin(draft: &Draft, request: Request) -> (Self, String) {
        let attempt = Attempt {
            mode: request.mode(),
            files: draft.files().clone(),
            name: None,
            // What was brought together by itself was never tried.
            checked: !matches!(request, Request::Combine { .. }),
            began: draft.began.clone(),
        };
        let files = format!("\n\nThe tool's files now:\n{}", listing(&attempt.files));
        let begins = match attempt.mode {
            Mode::Change if templates::is_blank(&attempt.files) => {
                format!("\n\n{START_IT}{files}")
            }
            _ => files,
        };
        (attempt, format!("{}{begins}", request.asked(draft)))
    }

    pub fn list_files(&self) -> String {
        listing(&self.files)
    }

    pub fn read_file(&self, path: &str) -> Result<String, AttemptError> {
        Ok(text::read(&self.files, &OwnPath::parse(path)?)?)
    }

    /// Answers the files it starts with.
    pub fn start_from_template(&mut self, template: Template) -> Result<String, AttemptError> {
        self.changes()?;
        self.files = started_from_template(&self.files, template)?;
        self.checked = false;
        Ok(format!(
            "The tool is now a copy of the {} template. Read AGENTS.md before changing it. Its files:\n{}",
            template.folder(),
            listing(&self.files)
        ))
    }

    /// Calls the tool `name`, for everyone who has it. Answers the name as
    /// it was kept.
    pub fn name_tool(&mut self, name: &str) -> Result<String, AttemptError> {
        self.changes()?;
        let name = tool_name(name).ok_or(AttemptError::NotAName)?;
        self.name = Some(name.clone());
        Ok(name)
    }

    /// The file is written whether it is new or replaces one.
    pub fn write_file(&mut self, path: &str, contents: &str) -> Result<(), AttemptError> {
        self.changes()?;
        let written = text::written(&self.files, &OwnPath::parse(path)?, contents);
        self.becomes(written)
    }

    /// Replaces the one place where `old` appears, so an edit can never land
    /// somewhere its author did not look at.
    pub fn edit_file(&mut self, path: &str, old: &str, new: &str) -> Result<(), AttemptError> {
        self.changes()?;
        let edited = text::edited(&self.files, &OwnPath::parse(path)?, old, new)?;
        self.becomes(edited)
    }

    pub fn delete_file(&mut self, path: &str) -> Result<(), AttemptError> {
        self.changes()?;
        let deleted = text::deleted(&self.files, &OwnPath::parse(path)?)?;
        self.becomes(deleted)
    }

    fn changes(&self) -> Result<(), AttemptError> {
        match self.mode {
            Mode::Change => Ok(()),
            Mode::Question => Err(AttemptError::AQuestion),
        }
    }

    fn becomes(&mut self, files: ToolBundle) -> Result<(), AttemptError> {
        let bytes: usize = files.files().values().map(Vec::len).sum();
        if bytes > MAX_DRAFT_BYTES {
            return Err(AttemptError::TooHeavy(bytes));
        }
        self.files = files;
        self.checked = false;
        Ok(())
    }

    pub fn files(&self) -> &ToolBundle {
        &self.files
    }

    /// What the tool is to be called, if this names it.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn is_unchecked(&self) -> bool {
        !self.checked
    }

    /// Runs every check a tool must pass, with `page`, what the interface
    /// found when it rendered the files as they are now, and answers what
    /// came of it.
    pub async fn check(&mut self, page: PageShown) -> Result<String, AttemptError> {
        self.changes()?;
        let checked = check(&self.files, &self.began, page).await;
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

    /// The request finished: its files, and the name if it gave one, become
    /// the draft's. Says whether the
    /// draft is other than before.
    pub fn commit(&self, draft: &mut Draft) -> bool {
        draft.becomes(self.name(), self.files.clone())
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

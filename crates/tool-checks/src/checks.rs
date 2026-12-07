use serde::Serialize;
use serde_json::Value;
use tool::{OpRules, ProblemKind, Schema, Tool, ToolBundle, ToolError};

use crate::{fuzz, play};

/// What a node can say about a `.tool` file before keeping or installing it.
/// `problems` stop it; `notes` are worth fixing but stop nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub valid: bool,
    pub problems: Vec<Finding>,
    pub notes: Vec<Finding>,
}

/// One thing a check found, for an agent to act on by `kind` and `at`, and
/// for a person to read in `message`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: FindingKind,
    /// A file inside the tool, or the folder of an operation type such as
    /// `topics/polls/ops/vote`.
    pub at: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    NotATool,
    TooLarge,
    CheckCrashed,
    InvalidSchema,
    InvalidScript,
    NotExported,
    FailedToLoad,
    ReadmeMissing,
    ExampleDoesNotFit,
    ChecksFileInvalid,
    StepUnknownOpType,
    StepNameTaken,
    StepAccepted,
    StepRefused,
    TwoAnswers,
    RanOutOfSteps,
    RanOutOfMemory,
    Threw,
    NotBoolean,
    AcceptsMissingReference,
    AcceptsSeveralTypes,
    NoPayloadFits,
    NeverAccepted,
}

impl Finding {
    pub fn new(kind: FindingKind, at: impl Into<String>, message: impl Into<String>) -> Self {
        Finding {
            kind,
            at: at.into(),
            message: message.into(),
        }
    }
}

impl Report {
    /// A report of one problem that stopped every other check.
    pub fn refusing(finding: Finding) -> Self {
        Report {
            valid: false,
            problems: vec![finding],
            notes: Vec::new(),
        }
    }
}

pub const CHECKS_FILE: &str = "checks.json";
pub const README_FILE: &str = "README.md";

/// Every check, from whether the files make a tool at all to what its rules
/// do with made-up operations.
pub fn check(bundle: &ToolBundle, seed: u32) -> Report {
    let mut report = Report::default();
    match bundle.tool() {
        Ok(tool) => check_tool(&tool, seed, &mut report),
        Err(ToolError::Rules(problems)) => {
            report.problems.extend(problems.into_iter().map(|problem| {
                let kind = match problem.kind {
                    ProblemKind::InvalidSchema(_) => FindingKind::InvalidSchema,
                    ProblemKind::InvalidScript(_) => FindingKind::InvalidScript,
                    ProblemKind::NotExported(_) => FindingKind::NotExported,
                    ProblemKind::FailedToLoad(_) => FindingKind::FailedToLoad,
                };
                Finding::new(kind, problem.file.clone(), problem.to_string())
            }));
        }
        Err(error) => {
            report
                .problems
                .push(Finding::new(FindingKind::NotATool, "", error.to_string()))
        }
    }
    report.valid = report.problems.is_empty();
    report
}

fn check_tool(tool: &Tool, seed: u32, report: &mut Report) {
    if !tool.files().contains_key(README_FILE) {
        report.notes.push(Finding::new(
            FindingKind::ReadmeMissing,
            README_FILE,
            format!(
                "{README_FILE} is missing: it tells whoever gets the tool later that it is an eina de butxaca and where to read how to change it"
            ),
        ));
    }
    report.problems.extend(example_problems(tool));
    if tool.files().contains_key(CHECKS_FILE) {
        report.problems.extend(play::problems(tool));
    }
    let findings = fuzz::run(tool, seed);
    report.problems.extend(findings.problems);
    report.notes.extend(findings.notes);
}

/// A schema's `examples` show what its payloads look like, so each must fit.
fn example_problems(tool: &Tool) -> Vec<Finding> {
    let mut problems = Vec::new();
    for (topic_type, op_type, schema) in defined_op_types(tool) {
        let Some(Value::Array(examples)) = schema.json().get("examples") else {
            continue;
        };
        let file = format!("topics/{topic_type}/ops/{op_type}/schema.json");
        for (index, example) in examples.iter().enumerate() {
            if let Err(mismatch) = schema.check(example) {
                problems.push(Finding::new(
                    FindingKind::ExampleDoesNotFit,
                    file.clone(),
                    format!(
                        "{file}'s example {} does not match the schema: {mismatch}",
                        index + 1
                    ),
                ));
            }
        }
    }
    problems
}

/// Each operation type whose schema and validate the tool wrote itself, as
/// (topic type, operation type, schema).
pub(crate) fn defined_op_types(tool: &Tool) -> Vec<(&str, &str, &Schema)> {
    let mut found = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
        for (op_type, declared) in &topic.op_types {
            if let OpRules::DefinedByTool { schema, .. } = &declared.rules {
                found.push((topic_type.as_str(), op_type.as_str(), schema));
            }
        }
    }
    found
}

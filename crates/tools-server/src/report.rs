use serde::Serialize;
use tool::{ProblemKind, ToolBundle, ToolError};

/// What the server says about a `.tool` file. `problems` stop it from being
/// handed on; `notes` are worth fixing but stop nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub valid: bool,
    pub problems: Vec<Finding>,
    pub notes: Vec<Finding>,
}

/// For an agent to act on by `kind` and `at`, and for a person to read in
/// `message`.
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
    CheckCrashed,
    InvalidSchema,
    InvalidScript,
    NotExported,
    FailedToLoad,
    InvalidScenarios,
    ScenarioUnknownOpType,
    ScenarioNameTaken,
    ScenarioAccepted,
    ScenarioRefused,
    ReadmeMissing,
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

const README_FILE: &str = "README.md";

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
    pub fn refusing(finding: Finding) -> Self {
        Report {
            valid: false,
            problems: vec![finding],
            notes: Vec::new(),
        }
    }
}

/// What the app checks before installing (the tool compiles and its scenarios
/// hold), and on top of it what made-up operations show, told to an agent.
pub fn check(bundle: ToolBundle, seed: u32) -> Report {
    let mut report = Report::default();
    match bundle.compile() {
        Ok(tool) => {
            if !tool.files().contains_key(README_FILE) {
                report.notes.push(Finding::new(
                    FindingKind::ReadmeMissing,
                    README_FILE,
                    format!(
                        "{README_FILE} is missing: it tells whoever gets the tool later that it is an eina de butxaca and where to read how to change it"
                    ),
                ));
            }
            let fuzzed = tool_fuzzer::run(&tool, seed);
            report
                .problems
                .extend(fuzzed.problems.into_iter().map(from_fuzzer));
            report
                .notes
                .extend(fuzzed.notes.into_iter().map(from_fuzzer));
        }
        Err(ToolError::Rules(problems)) => {
            report.problems.extend(problems.into_iter().map(|problem| {
                let kind = match problem.kind {
                    ProblemKind::InvalidSchema(_) => FindingKind::InvalidSchema,
                    ProblemKind::InvalidScript(_) => FindingKind::InvalidScript,
                    ProblemKind::NotExported(_) => FindingKind::NotExported,
                    ProblemKind::FailedToLoad(_) => FindingKind::FailedToLoad,
                    ProblemKind::InvalidScenarios(_) => FindingKind::InvalidScenarios,
                    ProblemKind::ScenarioUnknownOpType(_) => FindingKind::ScenarioUnknownOpType,
                    ProblemKind::ScenarioNameTaken(_) => FindingKind::ScenarioNameTaken,
                    ProblemKind::ScenarioAccepted(_) => FindingKind::ScenarioAccepted,
                    ProblemKind::ScenarioRefused(_) => FindingKind::ScenarioRefused,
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

fn from_fuzzer(finding: tool_fuzzer::Finding) -> Finding {
    use tool_fuzzer::Kind;
    let kind = match finding.kind {
        Kind::TwoAnswers => FindingKind::TwoAnswers,
        Kind::RanOutOfSteps => FindingKind::RanOutOfSteps,
        Kind::RanOutOfMemory => FindingKind::RanOutOfMemory,
        Kind::Threw => FindingKind::Threw,
        Kind::NotBoolean => FindingKind::NotBoolean,
        Kind::AcceptsMissingReference => FindingKind::AcceptsMissingReference,
        Kind::AcceptsSeveralTypes => FindingKind::AcceptsSeveralTypes,
        Kind::NoPayloadFits => FindingKind::NoPayloadFits,
        Kind::NeverAccepted => FindingKind::NeverAccepted,
    };
    Finding::new(kind, finding.at, finding.message)
}

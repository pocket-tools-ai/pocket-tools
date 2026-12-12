//! Every check on a tool's files, as one report: what the tool editor's
//! coding agent reads when it checks its work.

use serde::Serialize;
use tool::ToolBundle;

use crate::Finding;

/// What the checks say about a tool's files. `problems` stop it from being
/// handed on from the editor; `notes` are worth fixing but stop nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub valid: bool,
    pub problems: Vec<Finding>,
    pub notes: Vec<Finding>,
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

/// What a draft must pass: it compiles, as the app checks before installing
/// a tool, its scenarios hold, and on top of it what made-up operations
/// show, told to an agent. The same `seed` makes up the same operations.
pub fn check(bundle: ToolBundle, seed: u32) -> Report {
    let (problems, fuzzed) = match bundle.compile() {
        Err(tool::ToolError(problems)) => (problems, None),
        Ok(tool) => match tool.check_scenarios() {
            problems if problems.is_empty() => (problems, Some(crate::run(&tool, seed))),
            problems => (problems, None),
        },
    };
    let mut report = Report {
        problems: problems
            .into_iter()
            .map(|problem| Finding::new(&problem.kind, &problem.file, problem.to_string()))
            .collect(),
        ..Report::default()
    };
    if let Some(fuzzed) = fuzzed {
        report.problems.extend(fuzzed.problems);
        report.notes.extend(fuzzed.notes);
    }
    report.valid = report.problems.is_empty();
    report
}

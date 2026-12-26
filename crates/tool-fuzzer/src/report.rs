//! Every check on a tool's files, as one report: what the tool editor's
//! coding agent reads when it checks its work.

use serde::{Serialize, ser::SerializeStruct};
use tool::ToolBundle;

use crate::Finding;

/// What the checks say about a tool's files. `problems` stop it from being
/// handed on from the editor; `notes` are worth fixing but stop nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub problems: Vec<Finding>,
    pub notes: Vec<Finding>,
}

impl Report {
    pub fn with_problem(finding: Finding) -> Self {
        Report {
            problems: vec![finding],
            notes: Vec::new(),
        }
    }

    pub fn valid(&self) -> bool {
        self.problems.is_empty()
    }
}

impl Serialize for Report {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut report = serializer.serialize_struct("Report", 3)?;
        report.serialize_field("valid", &self.valid())?;
        report.serialize_field("problems", &self.problems)?;
        report.serialize_field("notes", &self.notes)?;
        report.end()
    }
}

/// What a draft must pass: it compiles, as the app checks before installing
/// a tool, its scenarios hold, and on top of it what made-up operations
/// show, told to an agent. The same `seed` makes up the same operations.
pub fn check(bundle: ToolBundle, seed: u32) -> Report {
    let (problems, fuzzed) = match bundle.compile() {
        Err(tool::ToolError(problems)) => (problems, None),
        // Scenarios that fail do not stop the made-up operations: all a
        // compiled tool has wrong is told at once, so that one check is
        // enough to fix it.
        Ok(tool) => (tool.check_scenarios(), Some(crate::run(&tool, seed))),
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
    report
}

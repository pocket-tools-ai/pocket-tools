use serde::{Serialize, ser::SerializeStruct};
use tool::ToolBundle;

use crate::Finding;

/// `problems` keep a tool from leaving the editor; `notes` stop nothing.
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

pub fn check(bundle: ToolBundle, seed: u32) -> Report {
    let (problems, fuzzed) = match bundle.compile() {
        Err(tool::ToolError(problems)) => (problems, None),
        // Both, even if scenarios fail: one check tells all there is to fix.
        Ok(tool) => (tool.check_scenarios(), Some(crate::fuzz_rules(&tool, seed))),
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

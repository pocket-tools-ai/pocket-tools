use serde::Serialize;
use serde_json::Value;
use tool::ToolBundle;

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
    /// Named as `tool::ProblemKind` and `tool_fuzzer::Kind` name it, or one
    /// of the server's own: `not-a-tool`, `check-crashed`, `readme-missing`.
    pub kind: String,
    /// A file inside the tool, or the folder of an operation type such as
    /// `topics/polls/ops/vote`.
    pub at: String,
    pub message: String,
}

const README_FILE: &str = "README.md";

impl Finding {
    pub fn new(kind: &str, at: impl Into<String>, message: impl Into<String>) -> Self {
        Finding {
            kind: kind.to_string(),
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

/// The name serde gives a kind, whether it serializes as a bare name or, with
/// its detail, as `{ "kind": name, … }`.
fn kind_name(kind: &impl Serialize) -> String {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => name,
        Ok(Value::Object(fields)) => fields
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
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
                    "readme-missing",
                    README_FILE,
                    format!(
                        "{README_FILE} is missing: it tells whoever gets the tool later that it is an eina de butxaca and where to read how to change it"
                    ),
                ));
            }
            let fuzzed = tool_fuzzer::run(&tool, seed);
            let from_fuzzer = |finding: tool_fuzzer::Finding| {
                Finding::new(&kind_name(&finding.kind), finding.at, finding.message)
            };
            report
                .problems
                .extend(fuzzed.problems.into_iter().map(from_fuzzer));
            report
                .notes
                .extend(fuzzed.notes.into_iter().map(from_fuzzer));
        }
        Err(tool::ToolError(problems)) => {
            report.problems.extend(problems.into_iter().map(|problem| {
                Finding::new(
                    &kind_name(&problem.kind),
                    &problem.file,
                    problem.to_string(),
                )
            }));
        }
    }
    report.valid = report.problems.is_empty();
    report
}

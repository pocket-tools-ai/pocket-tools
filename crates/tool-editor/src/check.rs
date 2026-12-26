//! Whether the draft is a tool the person can be shown: every check a tool
//! must pass, on the version the draft would become, with what rendering it
//! found folded in. The page's errors are problems; what its layout looks
//! like, and what is on the screen, are for the model to know.

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tool::{
    Tool, ToolBundle,
    functions::{FunctionDefinition, ToolFunction},
    ui_path,
};
use tool_fuzzer::{
    Finding, example_of,
    report::{self, Report},
};

use crate::{
    changed_tools::{ChangedTools, OtherTool, with_changes},
    render::{PageFinding, RenderOutcome},
    simulated_backend::{SimulatedBackend, SimulatedBackendError},
};

/// The made-up operations are the same on every check, so a problem does not
/// come and go between two of them.
const CHECK_SEED: u32 = 1;
/// A page may say a lot: past these the model is shown no more.
const MAX_PAGE_ERRORS: usize = 20;
const MAX_LAYOUT_NOTES: usize = 20;
const MAX_OUTLINE_LINES: usize = 80;
const MAX_FINDING_CHARS: usize = 300;
const MAX_OUTLINE_LINE_CHARS: usize = 160;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct CheckReport {
    #[serde(flatten)]
    pub(crate) report: Report,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) on_screen: Vec<String>,
}

impl CheckReport {
    pub(crate) fn to_json_for_model(&self) -> String {
        serde_json::to_string_pretty(self).expect("a report is plain data")
    }
}

/// Checks `next`, the version the tool would have after `before`, and the
/// others that change with it, with what the interface found when it
/// rendered the tool as it is now, mid-change.
pub(crate) async fn check(
    before: Arc<Tool>,
    next: ToolBundle,
    other_tools: &[OtherTool],
    changed_tools: &ChangedTools,
    page: RenderOutcome,
) -> CheckReport {
    let (other_tools, changed_tools) = (other_tools.to_vec(), changed_tools.clone());
    let checked = tokio::task::spawn_blocking(move || {
        let mut report = report_on(&before, next.clone());
        report
            .problems
            .extend(problems_of_changed_tools(&changed_tools));
        let other_tools = with_changes(&other_tools, &changed_tools);
        report
            .notes
            .extend(external_functions_no_tool_has(next, &other_tools));
        report
    })
    .await;
    let report = checked.unwrap_or_else(|error| {
        Report::with_problem(Finding::new(
            "check-crashed",
            "",
            format!("checking the tool failed: {error}"),
        ))
    });
    add_page_findings(report, page)
}

fn report_on(before: &Arc<Tool>, next: ToolBundle) -> Report {
    let mut report = report::check(next.clone(), CHECK_SEED);
    if let Ok(tool) = next.compile() {
        run_functions(before, &Arc::new(tool), &mut report);
    }
    report
}

/// Calls each function once, with an example of what it takes, on what the
/// tool's scenarios write. One that is new, or that worked `before`, must
/// work. Any other may be right to refuse a made-up input: that is a note.
fn run_functions(before: &Arc<Tool>, tool: &Arc<Tool>, report: &mut Report) {
    for (name, function) in tool.functions() {
        let Some(input) = example_of(&function.definition.input) else {
            continue;
        };
        let Err(why) = run_function(tool, function, &input) else {
            continue;
        };
        let failure = Finding::new(
            "function-fails",
            format!("functions/{name}/index.js"),
            cut(&format!("called with {input}: {why}"), MAX_FINDING_CHARS),
        );
        let had = before.function(&function.definition.hash);
        if had.is_none_or(|had| run_function(before, had, &input).is_ok()) {
            report.problems.push(failure);
        } else {
            report.notes.push(failure);
        }
    }
}

fn run_function(
    tool: &Arc<Tool>,
    function: &ToolFunction,
    input: &Value,
) -> Result<Value, SimulatedBackendError> {
    SimulatedBackend::with_scenario_data(tool.clone())?.try_function(function, input)
}

fn problems_of_changed_tools(changed_tools: &ChangedTools) -> Vec<Finding> {
    let mut problems = Vec::new();
    for (tool_id, changed) in changed_tools {
        let report = report_on(&changed.before().tool, changed.next_version());
        for problem in report.problems {
            problems.push(Finding {
                at: format!("{} of the tool {tool_id}", problem.at),
                ..problem
            });
        }
    }
    problems
}

/// Two definitions a word apart are two functions, and nothing else says so.
fn external_functions_no_tool_has(next: ToolBundle, other_tools: &[OtherTool]) -> Vec<Finding> {
    let Ok(tool) = next.compile() else {
        return Vec::new();
    };
    let some_tool_has = |definition: &FunctionDefinition| {
        let mut other_tools = other_tools.iter();
        other_tools.any(|other| other.tool.function(&definition.hash).is_some())
    };
    let external_functions = tool.external_functions().iter();
    external_functions
        .filter(|(_, definition)| !some_tool_has(definition))
        .map(|(name, _)| {
            Finding::new(
                "no-tool-has-it",
                format!("external-functions/{name}.json"),
                "none of the person's tools has this function: one that does has the same definition, word for word, in its functions/",
            )
        })
        .collect()
}

fn cut(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

fn finding(found: PageFinding) -> Finding {
    Finding::new(
        found.kind.as_str(),
        cut(&found.at, MAX_FINDING_CHARS),
        cut(&found.message, MAX_FINDING_CHARS),
    )
}

/// A page that could not be shown is a note, never a reason to fail; one
/// that never finished is the tool's own problem.
fn add_page_findings(mut report: Report, page: RenderOutcome) -> CheckReport {
    let page = match page {
        RenderOutcome::Rendered(page) => page,
        RenderOutcome::DidNotFinishWithin(within_seconds) => {
            report.problems.push(Finding::new(
                "did-not-finish",
                ui_path("index.html"),
                format!(
                    "the page did not finish loading within {within_seconds} seconds, so nothing on its screen was checked: look for a loop that never ends or a call it waits on that never answers"
                ),
            ));
            return CheckReport {
                report,
                on_screen: Vec::new(),
            };
        }
        RenderOutcome::CouldNotRender(why) => {
            report.notes.push(Finding::new(
                "not-rendered",
                ui_path("index.html"),
                format!("the tool could not be shown, so nothing on its screen was checked: {why}"),
            ));
            return CheckReport {
                report,
                on_screen: Vec::new(),
            };
        }
    };
    let errors = page.errors.len();
    report
        .problems
        .extend(page.errors.into_iter().take(MAX_PAGE_ERRORS).map(finding));
    if errors > MAX_PAGE_ERRORS {
        report.problems.push(Finding::new(
            "more-page-errors",
            ui_path("index.html"),
            format!("and {} more errors on the page", errors - MAX_PAGE_ERRORS),
        ));
    }
    report
        .notes
        .extend(page.layout.into_iter().take(MAX_LAYOUT_NOTES).map(finding));
    let mut on_screen: Vec<String> = page
        .outline
        .iter()
        .take(MAX_OUTLINE_LINES)
        .map(|line| cut(line, MAX_OUTLINE_LINE_CHARS))
        .collect();
    if page.outline.len() > MAX_OUTLINE_LINES {
        on_screen.push(format!(
            "… and {} more",
            page.outline.len() - MAX_OUTLINE_LINES
        ));
    }
    CheckReport { report, on_screen }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::RenderReport;

    fn passing() -> Report {
        Report::default()
    }

    fn found(kind: &str, message: &str) -> PageFinding {
        PageFinding {
            kind: kind.to_string(),
            at: "app.js:3".to_string(),
            message: message.to_string(),
        }
    }

    #[test]
    fn errors_on_the_page_are_problems() {
        let page = RenderReport {
            errors: vec![found("uncaught-exception", "items is not defined")],
            ..RenderReport::default()
        };

        let checked = add_page_findings(passing(), RenderOutcome::Rendered(page));

        assert!(!checked.report.valid());
        assert_eq!(
            checked.report.problems,
            [Finding::new(
                "uncaught-exception",
                "app.js:3",
                "items is not defined"
            )]
        );
    }

    #[test]
    fn layout_findings_are_notes_and_never_fail_the_check() {
        let page = RenderReport {
            layout: vec![found("covers-text", "a.fab covers \"Nothing yet\"")],
            outline: vec!["div.fab a \"+\" 318,740 56×56".to_string()],
            ..RenderReport::default()
        };

        let checked = add_page_findings(passing(), RenderOutcome::Rendered(page));

        assert!(checked.report.valid());
        assert!(checked.report.problems.is_empty());
        assert_eq!(checked.report.notes[0].kind, "covers-text");
        assert_eq!(checked.on_screen, ["div.fab a \"+\" 318,740 56×56"]);
    }

    #[test]
    fn a_page_without_errors_leaves_a_failing_check_failing() {
        let failing = Report::with_problem(Finding::new("compile", ui_path("app.js"), "nope"));

        let checked = add_page_findings(
            failing.clone(),
            RenderOutcome::Rendered(RenderReport::default()),
        );

        assert_eq!(checked.report, failing);
    }

    #[test]
    fn a_tool_nothing_could_show_is_only_a_note() {
        let checked = add_page_findings(
            passing(),
            RenderOutcome::CouldNotRender("no window".to_string()),
        );

        assert!(checked.report.valid());
        assert!(checked.report.problems.is_empty());
        assert_eq!(checked.report.notes[0].kind, "not-rendered");
        assert!(checked.report.notes[0].message.contains("no window"));
        assert!(checked.on_screen.is_empty());
    }

    #[test]
    fn a_page_that_never_finishes_is_a_problem() {
        let checked = add_page_findings(passing(), RenderOutcome::DidNotFinishWithin(10));

        assert!(!checked.report.valid());
        assert_eq!(checked.report.problems[0].kind, "did-not-finish");
        assert!(
            checked.report.problems[0]
                .message
                .contains("did not finish loading within 10 seconds")
        );
        assert!(checked.on_screen.is_empty());
    }

    #[test]
    fn what_a_page_says_is_cut_to_size() {
        let page = RenderReport {
            errors: vec![found("console-error", &"x".repeat(10_000)); 50],
            outline: vec!["p".to_string(); 500],
            ..RenderReport::default()
        };

        let checked = add_page_findings(passing(), RenderOutcome::Rendered(page));

        assert_eq!(checked.report.problems.len(), MAX_PAGE_ERRORS + 1);
        assert!(checked.report.problems[0].message.chars().count() <= MAX_FINDING_CHARS + 1);
        assert_eq!(
            checked.report.problems[MAX_PAGE_ERRORS].kind,
            "more-page-errors"
        );
        assert_eq!(checked.on_screen.len(), MAX_OUTLINE_LINES + 1);
    }

    #[test]
    fn the_model_is_told_what_is_on_screen_next_to_the_findings() {
        let page = RenderReport {
            outline: vec!["h1 \"Compra\"".to_string()],
            ..RenderReport::default()
        };

        let told =
            serde_json::to_value(add_page_findings(passing(), RenderOutcome::Rendered(page)))
                .unwrap();

        assert_eq!(told["valid"], true);
        assert_eq!(told["on_screen"][0], "h1 \"Compra\"");
    }
}

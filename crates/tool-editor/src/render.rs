//! Looking at the draft as the person would: whoever renders it says what
//! went wrong on the page and what is on the screen, and the check takes
//! that in with everything else.

use serde::{Deserialize, Serialize};
use tool::ToolBundle;
use tool_fuzzer::{Finding, report::Report};

/// A page may say a lot: past these the model is shown no more.
const MAX_PAGE_ERRORS: usize = 20;
const MAX_LAYOUT_NOTES: usize = 20;
const MAX_OUTLINE_LINES: usize = 80;
const MAX_FINDING_CHARS: usize = 300;
const MAX_OUTLINE_LINE_CHARS: usize = 160;

/// Shows a tool's files the way the person would see them, and says what
/// came of it. Where nothing can show them, or it takes too long, it says
/// why instead.
#[async_trait::async_trait]
pub trait Renderer: Send + Sync {
    async fn render(&self, files: &ToolBundle) -> Result<RenderReport, NotRendered>;
}

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
#[error("{0}")]
pub struct NotRendered(pub String);

/// What the page showed once it had loaded and settled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderReport {
    /// Uncaught exceptions, unhandled rejections, `console.error` and
    /// resources that failed to load. Each one keeps the change from being
    /// shown.
    pub errors: Vec<PageFinding>,
    /// Text something covers, the page running wider than the screen, text
    /// cut short, tap targets too small. Often on purpose, so they are only
    /// pointed out.
    pub layout: Vec<PageFinding>,
    pub outline: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageFinding {
    pub kind: String,
    /// The file and line an error came from, or the element a layout
    /// finding is about.
    pub at: String,
    pub message: String,
}

/// Every check's report, and what was on screen when the draft was
/// rendered: so the model knows what the person would see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct CheckReport {
    #[serde(flatten)]
    pub(crate) report: Report,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) on_screen: Vec<String>,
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

/// Takes what rendering found into `report`: the page's errors are problems,
/// what its layout looks like are notes, and a page that could not be
/// rendered is a note too, never a reason to fail.
pub(crate) fn fold(mut report: Report, rendered: Result<RenderReport, NotRendered>) -> CheckReport {
    let page = match rendered {
        Ok(page) => page,
        Err(why) => {
            report.notes.push(Finding::new(
                "not-rendered",
                "index.html",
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
            "index.html",
            format!("and {} more errors on the page", errors - MAX_PAGE_ERRORS),
        ));
    }
    report
        .notes
        .extend(page.layout.into_iter().take(MAX_LAYOUT_NOTES).map(finding));
    report.valid = report.valid && errors == 0;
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

    fn passing() -> Report {
        Report {
            valid: true,
            ..Report::default()
        }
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

        let checked = fold(passing(), Ok(page));

        assert!(!checked.report.valid);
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

        let checked = fold(passing(), Ok(page));

        assert!(checked.report.valid);
        assert!(checked.report.problems.is_empty());
        assert_eq!(checked.report.notes[0].kind, "covers-text");
        assert_eq!(checked.on_screen, ["div.fab a \"+\" 318,740 56×56"]);
    }

    #[test]
    fn a_page_without_errors_leaves_a_failing_check_failing() {
        let failing = Report::refusing(Finding::new("compile", "app.js", "nope"));

        let checked = fold(failing.clone(), Ok(RenderReport::default()));

        assert_eq!(checked.report, failing);
    }

    #[test]
    fn a_tool_that_could_not_be_rendered_is_only_a_note() {
        let checked = fold(passing(), Err(NotRendered("it took too long".to_string())));

        assert!(checked.report.valid);
        assert_eq!(checked.report.notes[0].kind, "not-rendered");
        assert!(checked.report.notes[0].message.contains("it took too long"));
        assert!(checked.on_screen.is_empty());
    }

    #[test]
    fn what_a_page_says_is_cut_to_size() {
        let page = RenderReport {
            errors: vec![found("console-error", &"x".repeat(10_000)); 50],
            outline: vec!["p".to_string(); 500],
            ..RenderReport::default()
        };

        let checked = fold(passing(), Ok(page));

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

        let told = serde_json::to_value(fold(passing(), Ok(page))).unwrap();

        assert_eq!(told["valid"], true);
        assert_eq!(told["on_screen"][0], "h1 \"Compra\"");
    }
}

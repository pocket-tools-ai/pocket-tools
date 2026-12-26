//! Looking at the draft as the person would: the interface renders it and
//! says what went wrong on the page and what is on the screen.

use serde::{Deserialize, Serialize};

/// What the interface found when it rendered an attempt's files. A page
/// that does not finish is the tool's to fix; nothing being there to show
/// it is not.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RenderOutcome {
    Rendered(RenderReport),
    DidNotFinishWithin(u64),
    CouldNotRender(String),
}

/// What the page showed once it had loaded and settled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct PageFinding {
    pub kind: String,
    /// The file and line an error came from, or the element a layout
    /// finding is about.
    pub at: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_answers_in_camel_case() {
        let shown: RenderOutcome = serde_json::from_value(serde_json::json!({
            "rendered": {
                "errors": [{ "kind": "unhandled-rejection", "at": "app.js:4", "message": "nope" }],
                "layout": [],
                "outline": ["h1 0,0 390×44 \"Hola\""],
            }
        }))
        .unwrap();
        let RenderOutcome::Rendered(report) = shown else {
            panic!("it was rendered");
        };
        assert_eq!(report.errors[0].at, "app.js:4");
        let unfinished: RenderOutcome =
            serde_json::from_value(serde_json::json!({ "didNotFinishWithin": 10 })).unwrap();
        assert_eq!(unfinished, RenderOutcome::DidNotFinishWithin(10));
        let unshown: RenderOutcome =
            serde_json::from_value(serde_json::json!({ "nothingShowedIt": "no" })).unwrap();
        assert_eq!(unshown, RenderOutcome::CouldNotRender("no".to_string()));
    }
}

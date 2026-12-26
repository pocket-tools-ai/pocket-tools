use serde::{Deserialize, Serialize};

/// Not finishing is the tool's to fix; having nothing to render it with is not.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RenderOutcome {
    Rendered(RenderReport),
    DidNotFinishWithin(u64),
    CouldNotRender(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderReport {
    /// Any of these fails the check.
    pub errors: Vec<PageFinding>,
    /// Often on purpose, so these never fail the check.
    pub layout: Vec<PageFinding>,
    pub outline: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct PageFinding {
    pub kind: String,
    /// The file and line of an error, or the element of a layout finding.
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
            serde_json::from_value(serde_json::json!({ "couldNotRender": "no" })).unwrap();
        assert_eq!(unshown, RenderOutcome::CouldNotRender("no".to_string()));
    }
}

//! Looking at the draft as the person would: whoever renders it says what
//! went wrong on the page and what is on the screen.

use serde::{Deserialize, Serialize};
use tool::ToolBundle;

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

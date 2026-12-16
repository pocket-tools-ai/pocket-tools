//! What the tool editor's coding agent does to a tool, where the tool is,
//! on the phone: a draft of the tool's files, and each request's attempt
//! on a copy of them. Whoever runs the agent's loop hands the model what an
//! attempt answers, and the attempt's files become the draft's once a
//! request finishes.
//!
//! A change may edit the draft, and is done only once it passes every check
//! a tool must pass. A question reads and never edits. Either can be
//! dropped at any point: nothing of it stays.

mod attempt;
mod check;
mod draft;
mod merge;
mod render;
#[cfg(feature = "test-support")]
pub mod scripted;
mod stand_in;
mod templates;
mod text;

pub use attempt::{Attempt, AttemptError, INSTRUCTIONS, Opening, Request};
pub use draft::{Draft, DraftError};
pub use merge::{Conflict, Merged, merge};
pub use render::{NotRendered, PageFinding, RenderReport, Renderer};
pub use stand_in::{StandIn, StandInError};
pub use templates::{Template, blank};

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
mod blank;
mod changed_tools;
mod check;
mod draft;
mod merge;
mod naming;
mod only_adds;
mod render;
mod simulated_backend;
mod text;

pub use attempt::{Attempt, AttemptError, INSTRUCTIONS, MAX_DRAFT_BYTES, Request};
pub use blank::{blank_tool_files, files_in_embedded_dir};
pub use changed_tools::{ChangedTool, OtherTool};
pub use draft::Draft;
pub use merge::{Conflict, Merged, merge};
pub use naming::renamed;
pub use only_adds::NotAnAddition;
pub use render::{PageFinding, RenderOutcome, RenderReport};
pub use simulated_backend::{AnswerWithEvents, SimulatedBackend, SimulatedBackendError};

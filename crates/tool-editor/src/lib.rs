//! Each request works on a copy of the draft's files, which becomes the draft only
//! once the request finishes: dropped before that, nothing of it stays.

mod attempt;
mod blank;
mod check;
mod draft;
mod merge;
mod naming;
mod one_language;
mod render;
mod simulated_backend;
mod text;

pub use attempt::{
    Attempt, AttemptError, EXAMPLES_REPOSITORY, INSTRUCTIONS, MAX_DRAFT_BYTES, Request,
};
pub use blank::{blank_tool_files, files_in_embedded_dir};
pub use draft::Draft;
pub use merge::{Conflict, Merged, merge};
pub use naming::renamed;
pub use render::{PageFinding, RenderOutcome, RenderReport};
pub use simulated_backend::{
    AnswerWithEvents, SimulatedBackend, SimulatedBackendError, SimulatedGroup,
};

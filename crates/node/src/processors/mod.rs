//! The steps every operation goes through, in order, before a tool sees it.
//! Each reads and writes only the operation's status in the shared table.

pub mod dependencies;
pub mod notification;
pub mod schema;
pub mod validation;

mod causal_past;

pub use causal_past::CausalPast;
